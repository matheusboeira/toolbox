use gpui::{ClickEvent, Context, Div, FontWeight, ParentElement as _, Styled as _, div, px};
use gpui_component::{
    Disableable as _, Icon,
    button::{Button, ButtonVariants as _},
};
use gpui_kit_assets::IconName;
use toolbox_core::debugger::Profile;
use toolbox_i18n::{Param, t, t_with};
use toolbox_theme::{ActivePalette as _, Palette, REM};

use crate::page::{DebuggerPage, Status, browser_key};

const CARDS_MAX_WIDTH: f32 = 48. * REM;
const CARD_GAP: f32 = REM;
const CARD_PADDING: f32 = 1.5 * REM;
const CARD_RADIUS: f32 = 0.75 * REM;
const ICON_SIZE: f32 = 1.25 * REM;
const TEXT_SM: f32 = 0.875 * REM;

fn profile_key(profile: Profile) -> &'static str {
    match profile {
        Profile::Dedicated => "dedicated",
        Profile::Main => "main",
    }
}

impl DebuggerPage {
    /// The two ways to connect, before a browser is.
    pub(crate) fn render_connect(&self, cx: &mut Context<Self>) -> Div {
        let palette = *cx.palette();
        div().child(
            div()
                .flex()
                .w_full()
                .gap(px(CARD_GAP))
                .max_w(px(CARDS_MAX_WIDTH))
                .child(self.connect_card(Profile::Dedicated, &palette, cx))
                .child(self.connect_card(Profile::Main, &palette, cx)),
        )
    }

    fn connect_card(&self, profile: Profile, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let key = profile_key(profile);
        let browser = browser_key(self.browser);
        let browser_name = t(&format!("debugger.browsers.{browser}"));
        let (icon, description) = match profile {
            Profile::Dedicated => (
                IconName::AppWindow,
                t("debugger.setup.dedicated.description"),
            ),
            Profile::Main => (IconName::Plug, t(&format!("debugger.setup.main.{browser}"))),
        };
        let button = Button::new(key)
            .label(t(&format!("debugger.profiles.{key}.action")))
            .disabled(self.status == Status::Connecting)
            .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                page.connect(profile, window, cx)
            }));
        let button = match profile {
            Profile::Dedicated => button.primary(),
            Profile::Main => button.outline(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_start()
            .gap(px(0.75 * REM))
            .p(px(CARD_PADDING))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(palette.border)
            .bg(palette.card)
            .child(
                Icon::new(icon)
                    .size(px(ICON_SIZE))
                    .text_color(palette.primary_ink),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(0.25 * REM))
                    .text_size(px(TEXT_SM))
                    .child(div().font_weight(FontWeight::MEDIUM).child(t_with(
                        &format!("debugger.setup.{key}.title"),
                        &[("browser", Param::Text(&browser_name))],
                    )))
                    .child(
                        div()
                            .text_color(palette.muted_foreground)
                            .child(description),
                    ),
            )
            .child(div().mt_auto().child(button))
    }
}
