use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use gpui_kit_assets::Assets;

// Every icon a page draws beyond gpui-component's own set must be listed here, or it draws nothing.
gpui_kit_assets::icon_assets!(
    PageIcons,
    [
        AppWindow,
        ArrowDownToDot,
        ArrowLeft,
        ArrowLeftRight,
        ArrowRight,
        ArrowUpFromDot,
        Braces,
        Bug,
        Check,
        ChevronDown,
        ChevronRight,
        ChevronsDownUp,
        ChevronsUpDown,
        CircleOff,
        CircleQuestionMark,
        Copy,
        ExternalLink,
        File,
        FileArchive,
        FileCode,
        FileImage,
        FileText,
        Folder,
        Funnel,
        Info,
        LocateFixed,
        Minimize,
        Moon,
        Pause,
        Pencil,
        Play,
        Plug,
        Plus,
        RedoDot,
        RefreshCw,
        RotateCcwClock,
        Search,
        SquareArrowOutUpRight,
        Star,
        StarFill,
        Sun,
        TextSearch,
        Trash,
        Unplug,
        X
    ]
);

/// gpui-component's own icons, plus the ones our pages name.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match PageIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(PageIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
