use gpui::{
    AppContext as _, ClickEvent, Context, Div, DragMoveEvent, Empty, InteractiveElement as _,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use toolbox_storage::AppStore as _;
use toolbox_theme::Palette;

use crate::{
    column_widths::{ColumnRow, ColumnSide, dragged_width},
    page::DebuggerPage,
};

pub(crate) const HANDLE_WIDTH: f32 = 8.;
const LINE_WIDTH: f32 = 1.;
const DRAGGED_LINE_WIDTH: f32 = 2.;

/// What a handle drags: the window follows it with `on_drag_move` on the columns' row.
pub(crate) struct ColumnDrag(ColumnSide);

impl DebuggerPage {
    pub(crate) fn column_width(&self, side: ColumnSide) -> f32 {
        match side {
            ColumnSide::Start => self.files_width,
            ColumnSide::End => self.sidebar_width,
        }
    }

    fn set_column_width(&mut self, side: ColumnSide, width: f32) {
        match side {
            ColumnSide::Start => self.files_width = width,
            ColumnSide::End => self.sidebar_width = width,
        }
    }

    pub(crate) fn drag_column(
        &mut self,
        event: &DragMoveEvent<ColumnDrag>,
        cx: &mut Context<Self>,
    ) {
        let side = event.drag(cx).0;
        let other = match side {
            ColumnSide::Start => ColumnSide::End,
            ColumnSide::End => ColumnSide::Start,
        };
        let has_other = side == ColumnSide::Start || self.files_panel.is_some();
        let row = ColumnRow {
            left: f32::from(event.bounds.left()),
            right: f32::from(event.bounds.right()),
            other_width: if has_other {
                self.column_width(other)
            } else {
                0.
            },
            gap: HANDLE_WIDTH,
        };
        let width = dragged_width(side, f32::from(event.event.position.x), row);
        self.dragged_column = Some(side);
        if width != self.column_width(side) {
            self.set_column_width(side, width);
            cx.notify();
        }
    }

    /// The width is stored once, when the handle is let go, not on every move.
    pub(crate) fn finish_column_drag(&mut self, cx: &mut Context<Self>) {
        let Some(side) = self.dragged_column.take() else {
            return;
        };
        self.store_column_width(side, cx);
        cx.notify();
    }

    fn reset_column(&mut self, side: ColumnSide, cx: &mut Context<Self>) {
        self.set_column_width(side, side.limits().initial);
        self.store_column_width(side, cx);
        cx.notify();
    }

    fn store_column_width(&self, side: ColumnSide, cx: &mut Context<Self>) {
        let width = self.column_width(side).to_string();
        let _ = cx.store_mut().set(side.key(), &width);
    }

    /// Dragging resizes the column beside it, a double click puts its first width back.
    pub(crate) fn render_column_handle(
        &self,
        side: ColumnSide,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let is_dragged = self.dragged_column == Some(side) && cx.has_active_drag();
        let hover_line = palette.border;
        div()
            .id(match side {
                ColumnSide::Start => "files-handle",
                ColumnSide::End => "sidebar-handle",
            })
            .group("column-handle")
            .flex()
            .flex_shrink_0()
            .justify_center()
            .w(px(HANDLE_WIDTH))
            .cursor_col_resize()
            .on_drag(ColumnDrag(side), |_, _, _, cx| cx.new(|_| Empty))
            .on_click(cx.listener(move |page, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    page.reset_column(side, cx);
                }
            }))
            .child(
                div()
                    .h_full()
                    .w(px(if is_dragged {
                        DRAGGED_LINE_WIDTH
                    } else {
                        LINE_WIDTH
                    }))
                    .when(is_dragged, |line| line.bg(palette.primary))
                    .when(!is_dragged, |line| {
                        line.group_hover("column-handle", move |line| line.bg(hover_line))
                    }),
            )
    }
}
