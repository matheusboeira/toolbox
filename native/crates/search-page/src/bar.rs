use std::{collections::HashMap, rc::Rc};

use gpui::{
    App, ClickEvent, Context, Div, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_component::{
    Icon, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::Input,
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use toolbox_i18n::{t, t_with};
use toolbox_theme::{ActivePalette as _, Palette, REM, TINT_STRONG};

use crate::{
    page::{SearchPage, SearchRoot},
    rows::files_per_root,
    search_run::{ContentOptions, SearchMode},
    shortcuts::shortcuts_help,
};

const BAR_GAP: f32 = 0.5 * REM;
const CONTROL_HEIGHT: f32 = 2. * REM;
const CONTROL_RADIUS: f32 = 0.5 * REM;
const TEXT_XS: f32 = 0.75 * REM;
const TEXT_SM: f32 = 0.875 * REM;
const ICON_SIZE: f32 = REM;
const SMALL_ICON_SIZE: f32 = 0.875 * REM;
const OPTION_SIZE: f32 = 1.5 * REM;
const FOLDER_HEIGHT: f32 = 1.625 * REM;
const FOLDER_MAX_WIDTH: f32 = 16. * REM;
const DISABLED_OPACITY: f32 = 0.5;

/// The text options, with the labels VS Code gives them.
const OPTION_TOGGLES: [(OptionToggle, &str, &str); 3] = [
    (
        OptionToggle::CaseSensitive,
        "Aa",
        "search.options.isCaseSensitive",
    ),
    (OptionToggle::WholeWord, "ab", "search.options.isWholeWord"),
    (OptionToggle::Regex, ".*", "search.options.isRegex"),
];

#[derive(Clone, Copy)]
enum OptionToggle {
    CaseSensitive,
    WholeWord,
    Regex,
}

impl OptionToggle {
    fn is_on(self, options: ContentOptions) -> bool {
        match self {
            Self::CaseSensitive => options.is_case_sensitive,
            Self::WholeWord => options.is_whole_word,
            Self::Regex => options.is_regex,
        }
    }

    fn flipped(self, options: ContentOptions) -> ContentOptions {
        match self {
            Self::CaseSensitive => ContentOptions {
                is_case_sensitive: !options.is_case_sensitive,
                ..options
            },
            Self::WholeWord => ContentOptions {
                is_whole_word: !options.is_whole_word,
                ..options
            },
            Self::Regex => ContentOptions {
                is_regex: !options.is_regex,
                ..options
            },
        }
    }
}

/// The case, whole word and regex toggles, shown dimmed and inert when `is_enabled` is false.
pub fn option_toggles(
    options: ContentOptions,
    is_enabled: bool,
    palette: &Palette,
    on_change: impl Fn(ContentOptions, &mut App) + 'static,
) -> Div {
    let on_change = Rc::new(on_change);
    div()
        .flex()
        .gap(px(0.125 * REM))
        .children(OPTION_TOGGLES.map(|(toggle, label, title_key)| {
            let on_change = on_change.clone();
            option_toggle((toggle, label, t(title_key)), options, is_enabled, palette).when(
                is_enabled,
                |item| {
                    item.on_click(move |_: &ClickEvent, _, cx| {
                        on_change(toggle.flipped(options), cx)
                    })
                },
            )
        }))
}

fn option_toggle(
    (toggle, label, title): (OptionToggle, &'static str, String),
    options: ContentOptions,
    is_enabled: bool,
    palette: &Palette,
) -> Stateful<Div> {
    let is_on = toggle.is_on(options);
    let (on_background, on_color, hover) = (
        palette.primary.opacity(TINT_STRONG),
        palette.primary_ink,
        palette.muted,
    );

    div()
        .id(label)
        .flex()
        .items_center()
        .justify_center()
        .h(px(OPTION_SIZE))
        .min_w(px(OPTION_SIZE))
        .px(px(0.375 * REM))
        .rounded(px(CONTROL_RADIUS))
        .font_family(toolbox_theme::MONO_FONT)
        .text_size(px(TEXT_XS))
        .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
        .when(is_on, |item| item.bg(on_background).text_color(on_color))
        .when(!is_enabled, |item| item.opacity(DISABLED_OPACITY))
        .when(is_enabled && !is_on, |item| {
            item.hover(move |item| item.bg(hover))
        })
        .child(label)
}

pub(crate) fn mode_icon(mode: SearchMode) -> IconName {
    match mode {
        SearchMode::All => IconName::Search,
        SearchMode::Apps => IconName::AppWindow,
        SearchMode::Documents => IconName::FileText,
        SearchMode::Content => IconName::TextSearch,
    }
}

fn folder_name(path: &str) -> &str {
    path.trim_end_matches('\\')
        .rsplit('\\')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

impl SearchPage {
    pub(crate) fn render_bar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(BAR_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(BAR_GAP))
                    .child(self.render_modes(cx))
                    .child(shortcuts_help()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(BAR_GAP))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .child(self.render_field(cx))
                            .children(self.render_ghost(cx))
                            .children(self.render_suggestions(cx)),
                    )
                    .child(self.render_scope_toggle(cx)),
            )
            .children(self.render_scope(cx))
            .child(self.render_folders(window, cx))
    }

    fn render_modes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let last = SearchMode::ALL.len() - 1;

        div()
            .flex()
            .children(SearchMode::ALL.iter().enumerate().map(|(index, mode)| {
                let mode = *mode;
                let label = t(&format!("search.modes.{}", mode.key()));
                div()
                    .id(mode.key())
                    .flex()
                    .items_center()
                    .gap(px(0.375 * REM))
                    .h(px(CONTROL_HEIGHT))
                    .px(px(0.75 * REM))
                    .text_size(px(TEXT_SM))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .border_1()
                    .border_color(palette.input)
                    .when(index > 0, |item| item.border_l_0())
                    .when(index == 0, |item| item.rounded_l(px(CONTROL_RADIUS)))
                    .when(index == last, |item| item.rounded_r(px(CONTROL_RADIUS)))
                    .map(|item| {
                        if mode == self.mode {
                            item.bg(palette.selected)
                        } else {
                            item.hover(|item| item.bg(palette.muted))
                        }
                    })
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        page.change_mode(mode, window, cx)
                    }))
                    .child(Icon::new(mode_icon(mode)).size(px(ICON_SIZE)))
                    .child(label)
            }))
    }

    fn render_field(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let is_content = self.mode == SearchMode::Content;
        let page = cx.entity().downgrade();
        let toggles = option_toggles(self.options, is_content, &palette, move |options, cx| {
            page.update(cx, |page, cx| page.change_options(options, cx))
                .ok();
        });

        Input::new(&self.input)
            .aria_label(t("search.input"))
            .prefix(
                Icon::new(IconName::Search)
                    .size(px(ICON_SIZE))
                    .text_color(palette.muted_foreground),
            )
            .suffix(toggles)
    }

    fn render_scope_toggle(&self, cx: &mut Context<Self>) -> Button {
        let palette = *cx.palette();
        let icon = Icon::new(IconName::Funnel)
            .size(px(ICON_SIZE))
            .when(self.scope.is_scoped(), |icon| {
                icon.text_color(palette.primary_ink)
            });

        Button::new("scope-toggle")
            .outline()
            .icon(icon)
            .tooltip(t("search.filter.label"))
            .selected(self.is_scope_shown)
            .on_click(cx.listener(|page, _: &ClickEvent, _, cx| page.toggle_scope_shown(cx)))
    }

    fn render_folders(&self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *cx.palette();
        let counts = self.is_showing_results.then(|| {
            let paths: Vec<String> = self.roots.iter().map(|root| root.path.clone()).collect();
            files_per_root(&self.search.files, &paths)
        });
        let empty = self.roots.is_empty().then(|| {
            div()
                .text_size(px(TEXT_SM))
                .text_color(palette.muted_foreground)
                .child(t("search.roots.empty"))
        });
        let add = Button::new("add-root")
            .ghost()
            .small()
            .icon(Icon::new(IconName::Plus).size(px(ICON_SIZE)))
            .tooltip(t("search.roots.add"))
            .on_click(cx.listener(|page, _: &ClickEvent, window, cx| page.add_root(window, cx)));
        let skipped: SharedString = t("search.roots.skipped").into();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(0.375 * REM))
            .children(empty)
            .children(
                self.roots
                    .iter()
                    .map(|root| self.folder_chip(root, counts.as_ref(), &palette, cx)),
            )
            .child(add)
            .child(
                div()
                    .ml_auto()
                    .min_w_0()
                    .truncate()
                    .text_size(px(TEXT_XS))
                    .text_color(palette.muted_foreground)
                    .child(skipped),
            )
    }

    fn folder_chip(
        &self,
        root: &SearchRoot,
        counts: Option<&HashMap<String, usize>>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let group: SharedString = format!("root-{}", root.path).into();
        let toggle_path = root.path.clone();
        let remove_path = root.path.clone();
        let path: SharedString = root.path.clone().into();
        let count = counts
            .filter(|_| root.is_on)
            .map(|counts| counts.get(&root.path).copied().unwrap_or(0));
        let remove_label = t_with(
            "search.roots.remove",
            &[("path", root.path.as_str().into())],
        );
        let text_color = if root.is_on {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        let muted = palette.muted_foreground;

        div()
            .group(group.clone())
            .flex()
            .min_w_0()
            .items_center()
            .h(px(FOLDER_HEIGHT))
            .rounded(px(CONTROL_RADIUS))
            .border_1()
            .border_color(palette.border)
            .when(root.is_on, |chip| chip.bg(palette.selected))
            .child(
                div()
                    .id(group.clone())
                    .flex()
                    .min_w_0()
                    .max_w(px(FOLDER_MAX_WIDTH))
                    .items_center()
                    .gap(px(0.375 * REM))
                    .pl(px(0.5 * REM))
                    .pr(px(0.25 * REM))
                    .text_size(px(TEXT_SM))
                    .text_color(text_color)
                    .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
                    .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                        page.toggle_root(&toggle_path, cx)
                    }))
                    .child(
                        Icon::new(IconName::Folder)
                            .size(px(SMALL_ICON_SIZE))
                            .flex_shrink_0(),
                    )
                    .child(div().truncate().child(folder_name(&root.path).to_owned()))
                    .children(count.map(|count| {
                        div()
                            .text_size(px(TEXT_XS))
                            .text_color(muted)
                            .child(count.to_string())
                    })),
            )
            .child(
                div()
                    .invisible()
                    .group_hover(group, |style| style.visible())
                    .child(
                        Button::new(SharedString::from(format!("remove-{}", root.path)))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::X).size(px(0.75 * REM)))
                            .tooltip(remove_label)
                            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                                page.remove_root(&remove_path, cx)
                            })),
                    ),
            )
    }
}
