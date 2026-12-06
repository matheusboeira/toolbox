pub const FILES_WIDTH_KEY: &str = "toolbox.debugger.filesWidth";
pub const SIDEBAR_WIDTH_KEY: &str = "toolbox.debugger.sidebarWidth";
pub const CODE_MIN_WIDTH: f32 = 320.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnLimits {
    pub min: f32,
    pub max: f32,
    pub initial: f32,
}

/// The columns beside the code, which take a handle each. The code column takes whatever is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnSide {
    /// The files column, left of its handle: it grows as the handle moves right.
    Start,
    /// The sidebar, right of its handle: it grows as the handle moves left.
    End,
}

impl ColumnSide {
    pub fn limits(self) -> ColumnLimits {
        match self {
            Self::Start => ColumnLimits {
                min: 200.,
                max: 450.,
                initial: 256.,
            },
            Self::End => ColumnLimits {
                min: 200.,
                max: 560.,
                initial: 288.,
            },
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Start => FILES_WIDTH_KEY,
            Self::End => SIDEBAR_WIDTH_KEY,
        }
    }
}

/// Where the columns sit, in window pixels: the row's edges, the other side column's width and the gap a handle
/// takes.
#[derive(Clone, Copy, Debug)]
pub struct ColumnRow {
    pub left: f32,
    pub right: f32,
    pub other_width: f32,
    pub gap: f32,
}

pub fn stored_width(saved: Option<&str>, side: ColumnSide) -> f32 {
    let limits = side.limits();
    saved
        .and_then(|saved| saved.parse::<f32>().ok())
        .filter(|width| width.is_finite())
        .map_or(limits.initial, |width| {
            width.clamp(limits.min, limits.max).round()
        })
}

/// The width that puts the column's edge under the pointer, within its limits and leaving the code its minimum.
pub fn dragged_width(side: ColumnSide, pointer_x: f32, row: ColumnRow) -> f32 {
    let limits = side.limits();
    let wanted = match side {
        ColumnSide::Start => pointer_x - row.left - row.gap / 2.,
        ColumnSide::End => row.right - pointer_x - row.gap / 2.,
    };
    let room = row.right - row.left - row.other_width - 2. * row.gap - CODE_MIN_WIDTH;
    wanted.min(limits.max).min(room).max(limits.min).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: ColumnRow = ColumnRow {
        left: 100.,
        right: 1300.,
        other_width: 288.,
        gap: 8.,
    };

    #[test]
    fn follows_the_pointer_from_each_side() {
        assert_eq!(dragged_width(ColumnSide::Start, 404., ROW), 300.);
        assert_eq!(dragged_width(ColumnSide::End, 996., ROW), 300.);
    }

    #[test]
    fn stops_at_the_limits() {
        assert_eq!(dragged_width(ColumnSide::Start, 120., ROW), 200.);
        assert_eq!(dragged_width(ColumnSide::Start, 1200., ROW), 450.);
        assert_eq!(dragged_width(ColumnSide::End, 200., ROW), 560.);
    }

    #[test]
    fn leaves_the_code_its_minimum() {
        let narrow = ColumnRow {
            right: 1000.,
            ..ROW
        };

        assert_eq!(dragged_width(ColumnSide::Start, 900., narrow), 276.);
    }

    #[test]
    fn reads_a_stored_width_within_the_limits() {
        assert_eq!(stored_width(None, ColumnSide::Start), 256.);
        assert_eq!(stored_width(Some("320"), ColumnSide::Start), 320.);
        assert_eq!(stored_width(Some("9999"), ColumnSide::End), 560.);
        assert_eq!(stored_width(Some("wide"), ColumnSide::End), 288.);
    }
}
