use std::{ops::Range, rc::Rc};

use gpui::{AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, div, list, px};
use toolbox_theme::{ActivePalette as _, REM};

use crate::{
    edit_value::is_editable_scope,
    inspect::scope_path,
    page::DebuggerPage,
    variables::{Owner, RowParent, VariableRow, variable_rows},
};

const AREA_PADDING: f32 = 0.75 * REM;
const SECTION_GAP: f32 = 0.75 * REM;
const ROW_GAP: f32 = 0.25 * REM;
pub(crate) const LIST_OVERDRAW: f32 = 200.;

/// One entry of the paused debug tab, which a virtual list draws only while it is in view.
#[derive(Clone)]
pub(crate) enum DebugItem {
    WatchHeading,
    WatchRow {
        index: usize,
        row: VariableRow,
    },
    WatchInput,
    Stack,
    ScopeHeading {
        index: usize,
    },
    Variable {
        scope_path: Rc<str>,
        index: usize,
        row: VariableRow,
    },
}

impl DebugItem {
    fn key(&self) -> String {
        match self {
            Self::WatchHeading => "watch".to_owned(),
            Self::WatchRow { row, .. } => row.path.clone(),
            Self::WatchInput => "watch-input".to_owned(),
            Self::Stack => "stack".to_owned(),
            Self::ScopeHeading { index } => format!("scope-heading-{index}"),
            Self::Variable { row, .. } => row.path.clone(),
        }
    }

    fn top_gap(&self) -> f32 {
        match self {
            Self::Variable { .. } | Self::WatchRow { .. } | Self::WatchInput => ROW_GAP,
            Self::WatchHeading | Self::Stack | Self::ScopeHeading { .. } => SECTION_GAP,
        }
    }
}

/// The part of `old` that `new` replaces, and how many items take its place: the keys both share at the start and
/// at the end stay, so opening a row keeps the scroll where it was.
pub(crate) fn changed_range(old: &[String], new: &[String]) -> (Range<usize>, usize) {
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (prefix..old.len() - suffix, new.len() - prefix - suffix)
}

impl DebuggerPage {
    fn shown_debug_items(&self) -> Vec<DebugItem> {
        let Some(frame) = self.selected_frame() else {
            return Vec::new();
        };
        let mut items = vec![DebugItem::WatchHeading];
        if self.is_section_open("watch") {
            let rows = self.watch_rows().into_iter().enumerate();
            items.extend(rows.map(|(index, row)| DebugItem::WatchRow { index, row }));
            items.extend(self.is_watch_input_shown.then_some(DebugItem::WatchInput));
        }
        items.push(DebugItem::Stack);
        let tree = self.inspection.tree();
        for (index, scope) in frame.scopes.iter().enumerate() {
            items.push(DebugItem::ScopeHeading { index });
            let path = scope_path(index);
            let variables = self.inspection.children.get(&path);
            let section = format!("scope-{}", scope.kind);
            let (Some(variables), true) = (variables, self.is_section_open(&section)) else {
                continue;
            };
            let parent = RowParent {
                path: &path,
                depth: 0,
                owner: is_editable_scope(&scope.kind).then_some(Owner::Scope {
                    number: scope.number,
                }),
            };
            let scope_path: Rc<str> = path.as_str().into();
            items.extend(
                variable_rows(&parent, variables, &tree)
                    .into_iter()
                    .enumerate()
                    .map(|(index, row)| DebugItem::Variable {
                        scope_path: scope_path.clone(),
                        index,
                        row,
                    }),
            );
        }
        items
    }

    /// Runs before each frame: the list keeps the measured heights of the items that did not change.
    pub(crate) fn sync_debug_list(&mut self) {
        let items = self.shown_debug_items();
        let keys: Vec<String> = items.iter().map(DebugItem::key).collect();
        let (range, count) = changed_range(&self.debug_list_keys, &keys);
        if !range.is_empty() || count > 0 {
            self.debug_list.splice(range, count);
        }
        self.debug_list_keys = keys;
        self.debug_items = Rc::new(items);
    }

    pub(crate) fn render_debug_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = cx.entity().downgrade();
        let items = self.debug_items.clone();
        list(self.debug_list.clone(), move |index, _, app| {
            let (Some(item), Some(page)) = (items.get(index), page.upgrade()) else {
                return div().into_any_element();
            };
            let is_last = index + 1 == items.len();
            let top_gap = if index == 0 {
                AREA_PADDING
            } else {
                item.top_gap()
            };
            let content = page.update(app, |page, cx| page.render_debug_item(item, cx));
            div()
                .px(px(AREA_PADDING))
                .pt(px(top_gap))
                .pb(px(if is_last { AREA_PADDING } else { 0. }))
                .child(content)
                .into_any_element()
        })
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_debug_item(&self, item: &DebugItem, cx: &mut Context<Self>) -> AnyElement {
        let palette = *cx.palette();
        match item {
            DebugItem::WatchHeading => self.render_watch_heading(cx).into_any_element(),
            DebugItem::WatchRow { index, row } => self
                .render_watch_row(*index, row, &palette, cx)
                .into_any_element(),
            DebugItem::WatchInput => div()
                .children(self.render_watch_input(cx))
                .into_any_element(),
            DebugItem::Stack => match &self.frames {
                Some(frames) => self
                    .render_call_stack(frames, &palette, cx)
                    .into_any_element(),
                None => div().into_any_element(),
            },
            DebugItem::ScopeHeading { index } => self.render_scope_heading(*index, cx),
            DebugItem::Variable {
                scope_path,
                index,
                row,
            } => self
                .render_variable_row(scope_path, *index, row, &palette, cx)
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn replaces_only_the_rows_that_changed() {
        let old = keys(&["watch", "stack", "a", "b"]);
        let new = keys(&["watch", "stack", "a", "a.x", "a.y", "b"]);

        assert_eq!(changed_range(&old, &new), (3..3, 2));
        assert_eq!(changed_range(&new, &old), (3..5, 0));
    }

    #[test]
    fn replaces_everything_when_nothing_is_shared() {
        assert_eq!(changed_range(&keys(&["a"]), &keys(&["b", "c"])), (0..1, 2));
        assert_eq!(changed_range(&keys(&[]), &keys(&["a"])), (0..0, 1));
    }
}
