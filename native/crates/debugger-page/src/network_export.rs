use std::{collections::HashMap, path::PathBuf};

use gpui::{
    Anchor, AnyElement, ClickEvent, Context, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::{
    Icon, Selectable as _, Sizable as _, WindowExt as _,
    button::Button,
    notification::{Notification, NotificationType},
    popover::{Popover, PopoverState},
};
use gpui_kit_assets::IconName;
use serde_json::{Value, json};
use toolbox_i18n::t;
use toolbox_theme::{ActivePalette as _, Palette, REM};

use crate::{
    files::TEXT_XS,
    har::har_of,
    network_requests::{NetworkRequest, NetworkSpeed},
    page::DebuggerPage,
    protocol::Reply,
    target_menu::{MENU_GAP, disabled_menu_row, menu_row},
};

const HAR_FILE_NAME: &str = "rede.har";
const MENU_WIDTH: f32 = 12. * REM;
const TEXT_SM: f32 = 0.875 * REM;

/// The requests being exported, waiting for the response bodies the browser still has.
pub struct HarExport {
    requests: Vec<NetworkRequest>,
    bodies: HashMap<String, String>,
    waiting: usize,
}

fn speed_label(speed: NetworkSpeed) -> String {
    t(&format!("debugger.network.speeds.{}", speed.key()))
}

impl DebuggerPage {
    /// Not kept between runs: a page still slowed down the next day would look broken.
    fn change_speed(&mut self, speed: NetworkSpeed) {
        self.call_in_tab(
            Reply::Speed(speed),
            "Network.emulateNetworkConditions",
            speed.conditions(),
        );
    }

    pub(crate) fn speed_changed(&mut self, speed: NetworkSpeed, cx: &mut Context<Self>) {
        self.network.speed = speed;
        cx.notify();
    }

    /// A new tab of the same session keeps the speed picked.
    pub(crate) fn apply_speed(&mut self) {
        if self.network.speed != NetworkSpeed::Full {
            let conditions = self.network.speed.conditions();
            self.call_in_tab(
                Reply::Ignored,
                "Network.emulateNetworkConditions",
                conditions,
            );
        }
    }

    fn export_har(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let requests: Vec<NetworkRequest> = self.network.shown(cx).into_iter().cloned().collect();
        let known = &self.network.body_search.bodies;
        let bodies: HashMap<String, String> = requests
            .iter()
            .filter_map(|request| {
                let body = known.get(&request.request_id)?;
                Some((request.request_id.clone(), body.clone()))
            })
            .collect();
        let asking: Vec<String> = requests
            .iter()
            .filter(|request| !bodies.contains_key(&request.request_id))
            .map(|request| request.request_id.clone())
            .collect();
        for request_id in &asking {
            self.call_in_tab(
                Reply::HarBody {
                    request_id: request_id.clone(),
                },
                "Network.getResponseBody",
                json!({ "requestId": request_id }),
            );
        }
        let export = HarExport {
            waiting: asking.len(),
            requests,
            bodies,
        };
        if export.waiting == 0 {
            self.save_har(export, window, cx);
            return;
        }
        self.network.export = Some(export);
        cx.notify();
    }

    /// Bodies the browser no longer has, or gives as bytes, are left out.
    pub(crate) fn har_body_replied(
        &mut self,
        request_id: String,
        result: Option<&Value>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(export) = &mut self.network.export else {
            return;
        };
        let body = result
            .filter(|result| result["base64Encoded"] != true)
            .and_then(|result| result["body"].as_str());
        if let Some(body) = body {
            export.bodies.insert(request_id, body.to_owned());
        }
        export.waiting = export.waiting.saturating_sub(1);
        if export.waiting > 0 {
            return;
        }
        if let Some(export) = self.network.export.take() {
            self.save_har(export, window, cx);
        }
        cx.notify();
    }

    fn save_har(&mut self, export: HarExport, window: &mut Window, cx: &mut Context<Self>) {
        let har = har_of(&export.requests, &export.bodies, env!("CARGO_PKG_VERSION"));
        let text = serde_json::to_string_pretty(&har).unwrap_or_default();
        let directory = std::env::home_dir().unwrap_or_default();
        let picked = cx.prompt_for_new_path(&directory, Some(HAR_FILE_NAME));
        cx.spawn_in(window, async move |page, cx| {
            let path = match picked.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => return,
                Ok(Err(error)) => return notify_export(&page, Err(error.to_string()), cx),
                Err(error) => return notify_export(&page, Err(error.to_string()), cx),
            };
            let written = cx
                .background_executor()
                .spawn(async move {
                    std::fs::write(&path, text)
                        .map(|()| path)
                        .map_err(|error| error.to_string())
                })
                .await;
            notify_export(&page, written, cx);
        })
        .detach();
    }

    /// While the network is slowed, the button says so: a slowed page is easy to forget about.
    pub(crate) fn render_network_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let speed = self.network.speed;
        let is_slowed = speed != NetworkSpeed::Full;
        let can_export = !self.network.shown(cx).is_empty() && self.network.export.is_none();
        let mut trigger = Button::new("network-menu")
            .outline()
            .small()
            .selected(is_slowed)
            .tooltip(t("debugger.network.menu"));
        trigger = if is_slowed {
            trigger
                .icon(Icon::new(IconName::Gauge))
                .label(speed_label(speed))
        } else {
            trigger.icon(Icon::new(IconName::Ellipsis))
        };
        let page = cx.entity().downgrade();
        Popover::new("network-menu-popover")
            .anchor(Anchor::TopRight)
            .offset(px(MENU_GAP))
            .trigger(trigger)
            .content(move |_, _, cx: &mut Context<PopoverState>| {
                let palette = *cx.palette();
                let export_page = page.clone();
                let (id, icon, label) = (
                    "network-export",
                    Some(IconName::Download),
                    t("debugger.network.exportHar"),
                );
                let export = if can_export {
                    menu_row(id, icon, label, &palette).on_click(cx.listener(
                        move |state, _: &ClickEvent, window, cx| {
                            state.dismiss(window, cx);
                            export_page
                                .update(cx, |page, cx| page.export_har(window, cx))
                                .ok();
                        },
                    ))
                } else {
                    disabled_menu_row(id, icon, label).text_color(palette.muted_foreground)
                };
                let speed_rows = NetworkSpeed::ALL.into_iter().map(|option| {
                    let page = page.clone();
                    let icon = (option == speed).then_some(IconName::Check);
                    menu_row(
                        ("network-speed", option as usize),
                        icon,
                        speed_label(option),
                        &palette,
                    )
                    .on_click(cx.listener(
                        move |state, _: &ClickEvent, window, cx| {
                            state.dismiss(window, cx);
                            page.update(cx, |page, _| page.change_speed(option)).ok();
                        },
                    ))
                });
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(MENU_WIDTH))
                    .text_size(px(TEXT_SM))
                    .child(export)
                    .child(div().my(px(0.25 * REM)).h_px().bg(palette.border))
                    .child(menu_heading(&palette))
                    .children(speed_rows)
                    .into_any_element()
            })
            .into_any_element()
    }
}

fn menu_heading(palette: &Palette) -> gpui::Div {
    div()
        .px(px(0.5 * REM))
        .py(px(0.25 * REM))
        .text_size(px(TEXT_XS))
        .text_color(palette.muted_foreground)
        .child(t("debugger.network.speed"))
}

fn notify_export(
    page: &gpui::WeakEntity<DebuggerPage>,
    written: Result<PathBuf, String>,
    cx: &mut gpui::AsyncWindowContext,
) {
    page.update_in(cx, |_, window, cx| {
        let note = match written {
            Ok(path) => Notification::success(path.display().to_string())
                .title(t("debugger.network.harExported")),
            Err(message) => Notification::new()
                .with_type(NotificationType::Error)
                .title(t("debugger.network.harFailed"))
                .message(message),
        };
        window.push_notification(note, cx);
    })
    .ok();
}
