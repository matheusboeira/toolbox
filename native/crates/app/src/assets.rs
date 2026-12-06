use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use gpui_kit_assets::Assets;

// Every icon a page draws beyond gpui-component's own set must be listed here, or it draws nothing.
gpui_kit_assets::icon_assets!(
    PageIcons,
    [
        AppWindow,
        ArrowDownToDot,
        ArrowDownUp,
        ArrowLeft,
        ArrowLeftRight,
        ArrowRight,
        ArrowUpFromDot,
        Ban,
        Braces,
        Bug,
        Check,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        ChevronUp,
        ChevronsDownUp,
        ChevronsUpDown,
        CircleOff,
        CircleQuestionMark,
        CircleX,
        Copy,
        Download,
        Ellipsis,
        ExternalLink,
        File,
        Files,
        FlaskConical,
        FileArchive,
        FileCode,
        FileDiff,
        FileImage,
        FilePen,
        FileText,
        Folder,
        FolderCode,
        FolderOpen,
        FolderX,
        Funnel,
        Gauge,
        Globe,
        GripVertical,
        HardDrive,
        Info,
        ListFilter,
        LocateFixed,
        Lock,
        LockOpen,
        Maximize2,
        Minimize,
        Minimize2,
        Moon,
        Pause,
        Pencil,
        PencilOff,
        Play,
        Plug,
        Plus,
        RedoDot,
        RefreshCw,
        RotateCcw,
        RotateCw,
        RotateCcwClock,
        Search,
        Send,
        SquareArrowOutUpRight,
        SquareTerminal,
        Star,
        StarFill,
        Sun,
        TextSearch,
        TriangleAlert,
        Undo2,
        Trash,
        Unplug,
        Upload,
        WandSparkles,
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
