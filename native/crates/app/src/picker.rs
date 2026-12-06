use gpui::{
    App, ClickEvent, Div, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::{Icon, WindowExt as _};
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TINT_EMPHASIS, TINT_LIGHT};

use crate::{ToolboxWindow, activity_bar::AppPage};

const PICKER_WIDTH: f32 = 48. * REM;
const PICKER_TOP: f32 = 4. * REM;
const CARD_MIN_WIDTH: f32 = 14. * REM;
const CARD_MIN_HEIGHT: f32 = 8. * REM;
const CARD_RADIUS: f32 = 0.75 * REM;
const ICON_TILE_SIZE: f32 = 2.25 * REM;
const ICON_SIZE: f32 = 1.25 * REM;
const TEXT_XS: f32 = 0.75 * REM;
const TEXT_SM: f32 = 0.875 * REM;

/// shortcut: every tool as a card, picked by click or Ctrl and its digit, with no filter field or arrow keys yet;
/// add them when there are enough tools to look for.
pub fn open_picker(
    current: AppPage,
    toolbox: WeakEntity<ToolboxWindow>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, _window, cx| {
        let palette = *cx.palette();
        let cards =
            AppPage::ALL.map(|page| tool_card(page, page == current, toolbox.clone(), &palette));

        dialog
            .title(t("app.picker.title"))
            .w(px(PICKER_WIDTH))
            .margin_top(px(PICKER_TOP))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(0.625 * REM))
                    .children(cards),
            )
    });
}

fn tool_card(
    page: AppPage,
    is_open: bool,
    toolbox: WeakEntity<ToolboxWindow>,
    palette: &Palette,
) -> Div {
    let (hover_border, hover_background) = (
        palette.primary.opacity(TINT_EMPHASIS),
        palette.primary.opacity(TINT_LIGHT),
    );
    let open_badge = is_open.then(|| {
        div()
            .ml_auto()
            .flex_shrink_0()
            .rounded(px(0.375 * REM))
            .bg(palette.selected)
            .px(px(0.375 * REM))
            .py(px(0.125 * REM))
            .text_size(px(TEXT_XS))
            .font_weight(FontWeight::MEDIUM)
            .child(t("app.picker.open"))
    });

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(CARD_MIN_WIDTH))
        .child(
            div()
                .id(SharedString::from(page.title()))
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(0.625 * REM))
                .min_h(px(CARD_MIN_HEIGHT))
                .p(px(0.875 * REM))
                .rounded(px(CARD_RADIUS))
                .border_1()
                .border_color(palette.border)
                .bg(palette.card)
                .text_size(px(TEXT_SM))
                .hover(move |card| card.border_color(hover_border).bg(hover_background))
                .on_click(move |_: &ClickEvent, window, cx| {
                    toolbox
                        .update(cx, |toolbox, cx| toolbox.show(page, window, cx))
                        .ok();
                    window.close_dialog(cx);
                })
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .items_center()
                        .gap(px(0.625 * REM))
                        .child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .size(px(ICON_TILE_SIZE))
                                .rounded(px(0.5 * REM))
                                .bg(palette.primary.opacity(TINT_LIGHT))
                                .text_color(palette.primary_ink)
                                .child(Icon::new(page.icon()).size(px(ICON_SIZE))),
                        )
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(page.title()),
                        )
                        .children(open_badge),
                )
                .child(
                    div()
                        .flex_1()
                        .text_color(palette.muted_foreground)
                        .child(page.description()),
                )
                .child(
                    div().flex().justify_end().child(
                        div()
                            .rounded(px(0.25 * REM))
                            .border_1()
                            .border_color(palette.border)
                            .px(px(0.25 * REM))
                            .font_family(MONO_FONT)
                            .text_size(px(TEXT_XS))
                            .text_color(palette.muted_foreground)
                            .child(format!("Ctrl+{}", page.shortcut_digit())),
                    ),
                ),
        )
}
