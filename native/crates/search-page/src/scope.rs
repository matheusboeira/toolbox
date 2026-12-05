use gpui::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, InteractiveElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div, px,
};
use gpui_component::{
    Icon,
    input::{Input, InputEvent, InputState},
    tooltip::Tooltip,
};
use gpui_kit_assets::IconName;
use serde::{Deserialize, Serialize};
use toolbox_i18n::{t, t_with};
use toolbox_theme::{ActivePalette as _, MONO_FONT, Palette, REM, TINT_LIGHT, TINT_STRONG};

use crate::page::SearchPage;

pub const SCOPE_KEY: &str = "toolbox.search.scope";

const TEXT_XS: f32 = 0.75 * REM;
const CLEAR_ICON_SIZE: f32 = 0.75 * REM;
const CHIP_RADIUS: f32 = 0.375 * REM;

/// Comma-separated globs, as VS Code takes them: `*.css, src/components`. An empty include takes every file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileScope {
    pub include: String,
    pub exclude: String,
}

pub fn globs_of(list: &str) -> Vec<&str> {
    list.split(',')
        .map(str::trim)
        .filter(|glob| !glob.is_empty())
        .collect()
}

impl FileScope {
    pub fn is_scoped(&self) -> bool {
        !globs_of(&self.include).is_empty() || !globs_of(&self.exclude).is_empty()
    }

    /// The folder search's single filter, where `!` in front of a glob excludes it.
    pub fn filter(&self) -> String {
        let excluded = globs_of(&self.exclude).into_iter().map(|glob| {
            if glob.starts_with('!') {
                glob.to_owned()
            } else {
                format!("!{glob}")
            }
        });

        globs_of(&self.include)
            .into_iter()
            .map(str::to_owned)
            .chain(excluded)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The include and exclude fields under the search bar.
pub struct ScopeFields {
    pub include: Entity<InputState>,
    pub exclude: Entity<InputState>,
    _changes: [Subscription; 2],
}

impl ScopeFields {
    pub fn new<Host: 'static>(
        scope: &FileScope,
        window: &mut Window,
        cx: &mut Context<Host>,
        on_change: fn(&mut Host, &mut Context<Host>),
    ) -> Self {
        let include = glob_field(&scope.include, "fileScope.includePlaceholder", window, cx);
        let exclude = glob_field(&scope.exclude, "fileScope.excludePlaceholder", window, cx);
        let changes = [&include, &exclude].map(|field| {
            cx.subscribe(field, move |host, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    on_change(host, cx);
                }
            })
        });

        Self {
            include,
            exclude,
            _changes: changes,
        }
    }

    pub fn scope(&self, cx: &App) -> FileScope {
        FileScope {
            include: self.include.read(cx).value().to_string(),
            exclude: self.exclude.read(cx).value().to_string(),
        }
    }

    pub fn clear(&self, window: &mut Window, cx: &mut App) {
        for field in [&self.include, &self.exclude] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }

    pub fn render(&self, palette: &Palette) -> Div {
        let field = |label_key: &str, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(0.25 * REM))
                .child(
                    div()
                        .text_size(px(TEXT_XS))
                        .text_color(palette.muted_foreground)
                        .child(t(label_key)),
                )
                .child(div().font_family(MONO_FONT).child(Input::new(input)))
        };

        div()
            .flex()
            .gap(px(0.75 * REM))
            .child(field("fileScope.include", &self.include))
            .child(field("fileScope.exclude", &self.exclude))
    }
}

/// Sums the filter up; a click on it calls `on_open`, its X `on_clear`.
pub fn scope_chip(
    scope: &FileScope,
    palette: &Palette,
    on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_clear: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let summary: SharedString = scope_summary(scope).into();
    let clear_label = t("fileScope.clear");
    let summary_title = summary.clone();

    div().flex().child(
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(0.25 * REM))
            .pr(px(0.25 * REM))
            .rounded(px(CHIP_RADIUS))
            .bg(palette.primary.opacity(TINT_LIGHT))
            .text_color(palette.primary_ink)
            .text_size(px(TEXT_XS))
            .child(
                div()
                    .id("scope-chip")
                    .min_w_0()
                    .truncate()
                    .px(px(0.5 * REM))
                    .py(px(0.25 * REM))
                    .rounded(px(CHIP_RADIUS))
                    .font_family(MONO_FONT)
                    .hover(|chip| chip.bg(palette.primary.opacity(TINT_STRONG)))
                    .tooltip(move |window, cx| {
                        Tooltip::new(summary_title.clone()).build(window, cx)
                    })
                    .on_click(on_open)
                    .child(summary),
            )
            .child(
                div()
                    .id("scope-clear")
                    .flex_shrink_0()
                    .p(px(0.125 * REM))
                    .rounded(px(CHIP_RADIUS))
                    .hover(|clear| clear.bg(palette.primary.opacity(TINT_STRONG)))
                    .tooltip(move |window, cx| Tooltip::new(clear_label.clone()).build(window, cx))
                    .on_click(on_clear)
                    .child(Icon::new(IconName::X).size(px(CLEAR_ICON_SIZE))),
            ),
    )
}

fn glob_field<Host>(
    value: &str,
    placeholder_key: &str,
    window: &mut Window,
    cx: &mut Context<Host>,
) -> Entity<InputState> {
    let value = value.to_owned();
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(t(placeholder_key))
            .default_value(value)
    })
}

impl SearchPage {
    pub(crate) fn scope_changed(&mut self, cx: &mut Context<Self>) {
        self.scope = self.scope_fields.scope(cx);
        self.save(SCOPE_KEY, &self.scope, cx);
        self.search_after_typing(cx);
    }

    pub(crate) fn toggle_scope_shown(&mut self, cx: &mut Context<Self>) {
        self.is_scope_shown = !self.is_scope_shown;
        cx.notify();
    }

    fn clear_scope(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scope_fields.clear(window, cx);
        self.scope = FileScope::default();
        self.save(SCOPE_KEY, &self.scope, cx);
        self.start_search(cx);
    }

    /// The fields when they are shown, else a chip that sums up the filter when there is one.
    pub(crate) fn render_scope(&self, cx: &mut Context<Self>) -> Option<Div> {
        let palette = *cx.palette();
        if self.is_scope_shown {
            return Some(self.scope_fields.render(&palette));
        }
        self.scope.is_scoped().then(|| {
            scope_chip(
                &self.scope,
                &palette,
                cx.listener(|page, _: &ClickEvent, _, cx| page.toggle_scope_shown(cx)),
                cx.listener(|page, _: &ClickEvent, window, cx| page.clear_scope(window, cx)),
            )
        })
    }
}

/// "só *.tsx · sem *.test.ts", as `FileScopeChip` sums the filter up.
pub fn scope_summary(scope: &FileScope) -> String {
    [
        ("fileScope.chip.include", &scope.include),
        ("fileScope.chip.exclude", &scope.exclude),
    ]
    .into_iter()
    .filter(|(_, list)| !globs_of(list).is_empty())
    .map(|(key, list)| {
        let globs = globs_of(list).join(", ");
        t_with(key, &[("globs", globs.as_str().into())])
    })
    .collect::<Vec<_>>()
    .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(include: &str, exclude: &str) -> FileScope {
        FileScope {
            include: include.to_owned(),
            exclude: exclude.to_owned(),
        }
    }

    #[test]
    fn splits_globs_on_commas_and_drops_the_empty_ones() {
        assert_eq!(
            globs_of(" *.ts, ,src/components ,"),
            vec!["*.ts", "src/components"]
        );
    }

    #[test]
    fn joins_includes_and_excludes_into_one_filter() {
        assert_eq!(
            scope("*.tsx, src", "*.test.ts, !mocks").filter(),
            "*.tsx, src, !*.test.ts, !mocks"
        );
        assert_eq!(scope("", "").filter(), "");
    }

    #[test]
    fn is_scoped_only_with_a_glob() {
        assert!(!scope(" , ", "").is_scoped());
        assert!(scope("", "*.log").is_scoped());
    }
}
