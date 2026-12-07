use std::sync::Arc;

use gpui::{Anchor, App, Global, Hsla, px, rgb};
use gpui_component::{Theme, ThemeMode, highlighter::HighlightTheme, scroll::ScrollbarMode};
use serde_json::{Value, json};

/// Geist's family name, when the app could load the font; the system UI font stands in otherwise.
pub const SANS_FONT: &str = "Geist";

pub const MONO_FONT: &str = "Consolas";

/// Tailwind's `rem`: every size below is written as the web UI's class gives it.
pub const REM: f32 = 16.;

/// The corner of everything the user types in or clicks: fields, editors and buttons.
pub const CONTROL_RADIUS: f32 = 0.5 * REM;

/// Tailwind's `text-xs`, `text-sm` and `rounded-md`.
pub const TEXT_XS: f32 = 0.75 * REM;
pub const TEXT_SM: f32 = 0.875 * REM;
pub const ROW_RADIUS: f32 = 0.375 * REM;

/// The three tints the web UI allows: `/10`, `/20` and `/40`.
pub const TINT_LIGHT: f32 = 0.1;
pub const TINT_STRONG: f32 = 0.2;
pub const TINT_EMPHASIS: f32 = 0.4;

/// The web UI's `text-muted-foreground/70`, for line numbers.
const LINE_NUMBER_OPACITY: f32 = 0.7;

/// shadcn's `hover:bg-primary/90` of the web UI's default button.
const PRIMARY_HOVER_OPACITY: f32 = 0.9;

/// GitHub's light and dark themes, as `src/lib/syntax-colors.ts` maps the grammars' captures.
const SYNTAX_STRING: [u32; 2] = [0x0a3069, 0xa5d6ff];
const SYNTAX_CONSTANT: [u32; 2] = [0x0550ae, 0x79c0ff];
const SYNTAX_KEY: [u32; 2] = [0x116329, 0x7ee787];
const SYNTAX_COMMENT: [u32; 2] = [0x6e7781, 0x8b949e];
const SYNTAX_KEYWORD: [u32; 2] = [0xcf222e, 0xff7b72];
const SYNTAX_FUNCTION: [u32; 2] = [0x8250df, 0xd2a8ff];
const SYNTAX_TYPE: [u32; 2] = [0x953800, 0xffa657];
const SYNTAX_INVALID: [u32; 2] = [0x82071e, 0xffa198];

/// The syntax colors, the one exception to the theme tokens.
#[derive(Clone, Copy, Debug)]
pub struct SyntaxPalette {
    pub comment: Hsla,
    pub keyword: Hsla,
    pub string: Hsla,
    pub constant: Hsla,
    pub function: Hsla,
    pub type_name: Hsla,
    pub tag: Hsla,
    pub invalid: Hsla,
}

impl SyntaxPalette {
    /// `mode` is 0 for light and 1 for dark, the order of the `SYNTAX_*` pairs.
    fn of_mode(mode: usize) -> Self {
        let color = |pair: [u32; 2]| Hsla::from(rgb(pair[mode]));

        Self {
            comment: color(SYNTAX_COMMENT),
            keyword: color(SYNTAX_KEYWORD),
            string: color(SYNTAX_STRING),
            constant: color(SYNTAX_CONSTANT),
            function: color(SYNTAX_FUNCTION),
            type_name: color(SYNTAX_TYPE),
            tag: color(SYNTAX_KEY),
            invalid: color(SYNTAX_INVALID),
        }
    }
}

/// The theme tokens of `src/index.css`, one set per mode.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub background: Hsla,
    pub foreground: Hsla,
    pub card: Hsla,
    pub popover: Hsla,
    pub primary: Hsla,
    pub primary_foreground: Hsla,
    pub primary_ink: Hsla,
    pub secondary: Hsla,
    pub muted: Hsla,
    pub muted_foreground: Hsla,
    pub accent: Hsla,
    pub destructive: Hsla,
    pub selected: Hsla,
    pub paused: Hsla,
    pub warning: Hsla,
    pub running: Hsla,
    pub edited: Hsla,
    pub match_hit: Hsla,
    pub match_current: Hsla,
    pub kind_app: Hsla,
    pub kind_document: Hsla,
    pub kind_code: Hsla,
    pub kind_archive: Hsla,
    pub kind_media: Hsla,
    pub syntax: SyntaxPalette,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub sidebar: Hsla,
    pub sidebar_foreground: Hsla,
    pub sidebar_accent: Hsla,
    pub sidebar_border: Hsla,
}

impl Global for Palette {}

impl Palette {
    pub fn light() -> Self {
        Self {
            is_dark: false,
            background: rgb(0xf5f5f5).into(),
            foreground: rgb(0x333333).into(),
            card: rgb(0xffffff).into(),
            popover: rgb(0xffffff).into(),
            primary: rgb(0x226bc0).into(),
            primary_foreground: rgb(0xffffff).into(),
            primary_ink: rgb(0x226bc0).into(),
            secondary: rgb(0xf2f2f2).into(),
            muted: rgb(0xececec).into(),
            muted_foreground: rgb(0x717171).into(),
            accent: rgb(0xdde5f2).into(),
            destructive: rgb(0xc51d28).into(),
            selected: rgb(0xcfe0f5).into(),
            paused: rgb(0xbf8803).into(),
            warning: rgb(0xbf8803).into(),
            running: rgb(0x388a34).into(),
            edited: rgb(0x1b81a8).into(),
            match_hit: rgb(0xf6c8a6).into(),
            match_current: rgb(0xf0a35e).into(),
            kind_app: rgb(0x7a3fd1).into(),
            kind_document: rgb(0xc2410c).into(),
            kind_code: rgb(0x0e7c86).into(),
            kind_archive: rgb(0x9a6700).into(),
            kind_media: rgb(0xb3266e).into(),
            syntax: SyntaxPalette::of_mode(0),
            border: rgb(0xe1e1e1).into(),
            input: rgb(0xcecece).into(),
            ring: rgb(0x226bc0).into(),
            sidebar: rgb(0xebebeb).into(),
            sidebar_foreground: rgb(0x333333).into(),
            sidebar_accent: rgb(0xdde5f2).into(),
            sidebar_border: rgb(0xe1e1e1).into(),
        }
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            background: rgb(0x1b1b1b).into(),
            foreground: rgb(0xcecece).into(),
            card: rgb(0x181818).into(),
            popover: rgb(0x1f1f1f).into(),
            primary: rgb(0x226bc0).into(),
            primary_foreground: rgb(0xffffff).into(),
            primary_ink: rgb(0x4daafc).into(),
            secondary: rgb(0x2e2e2e).into(),
            muted: rgb(0x262626).into(),
            muted_foreground: rgb(0x8b8b8b).into(),
            accent: rgb(0x23272b).into(),
            destructive: rgb(0xf47b78).into(),
            selected: rgb(0x04395e).into(),
            paused: rgb(0xcca700).into(),
            warning: rgb(0xcca700).into(),
            running: rgb(0x89d185).into(),
            edited: rgb(0x4aa8d8).into(),
            match_hit: rgb(0x623315).into(),
            match_current: rgb(0x9e6a03).into(),
            kind_app: rgb(0xb392f0).into(),
            kind_document: rgb(0xf0883e).into(),
            kind_code: rgb(0x56d4dd).into(),
            kind_archive: rgb(0xe3b341).into(),
            kind_media: rgb(0xf778ba).into(),
            syntax: SyntaxPalette::of_mode(1),
            border: rgb(0x383838).into(),
            input: rgb(0x3c3c3c).into(),
            ring: rgb(0x226bc0).into(),
            sidebar: rgb(0x1f1f1f).into(),
            sidebar_foreground: rgb(0xcecece).into(),
            sidebar_accent: rgb(0x2a2d2e).into(),
            sidebar_border: rgb(0x2b2b2b).into(),
        }
    }

    /// shadcn's ghost button hover: `bg-muted`, or `bg-muted/50` in dark mode.
    pub fn ghost_hover(&self) -> Hsla {
        if self.is_dark {
            self.muted.opacity(0.5)
        } else {
            self.muted
        }
    }
}

pub trait ActivePalette {
    fn palette(&self) -> &Palette;
}

impl ActivePalette for App {
    fn palette(&self) -> &Palette {
        self.global::<Palette>()
    }
}

/// Switches gpui-component's theme to the mode, then paints it with our tokens, so its controls match the page.
pub fn apply(mode: ThemeMode, cx: &mut App) {
    let palette = if mode.is_dark() {
        Palette::dark()
    } else {
        Palette::light()
    };
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| paint(theme, &palette));
    cx.set_global(palette);
}

fn paint(theme: &mut Theme, palette: &Palette) {
    theme.font_family = SANS_FONT.into();
    theme.mono_font_family = MONO_FONT.into();
    theme.mono_font_size = px(0.75 * REM);
    theme.radius = px(CONTROL_RADIUS);
    theme.shadow = false;
    theme.notification.placement = Anchor::BottomRight;
    theme.scrollbar_mode = ScrollbarMode::Always;
    theme.background = palette.background;
    theme.foreground = palette.foreground;
    theme.border = palette.border;
    theme.input = palette.input;
    theme.ring = palette.ring;
    theme.caret = palette.foreground;
    theme.selection = palette.primary.opacity(TINT_EMPHASIS);
    theme.primary = palette.primary;
    theme.primary_foreground = palette.primary_foreground;
    theme.button_primary = palette.primary;
    theme.button_primary_foreground = palette.primary_foreground;
    theme.button_primary_hover = palette.primary.opacity(PRIMARY_HOVER_OPACITY);
    theme.button_primary_active = palette.primary.opacity(PRIMARY_HOVER_OPACITY);
    theme.secondary = palette.secondary;
    theme.secondary_foreground = palette.foreground;
    theme.secondary_hover = palette.ghost_hover();
    theme.muted = palette.muted;
    theme.muted_foreground = palette.muted_foreground;
    theme.accent = palette.accent;
    theme.accent_foreground = palette.foreground;
    theme.danger = palette.destructive;
    theme.popover = palette.popover;
    theme.popover_foreground = palette.foreground;
    theme.list_hover = palette.accent;
    theme.list_active = palette.selected;
    theme.sidebar = palette.sidebar;
    theme.sidebar_foreground = palette.sidebar_foreground;
    theme.sidebar_accent = palette.sidebar_accent;
    theme.sidebar_border = palette.sidebar_border;
    theme.scrollbar = palette.background.opacity(0.);
    theme.scrollbar_thumb = palette.muted_foreground.opacity(TINT_EMPHASIS);
    theme.highlight_theme = Arc::new(editor_theme(&theme.highlight_theme, palette));
}

/// The code editor without its own backgrounds or current-line band, as the web UI's code area draws none.
fn editor_theme(base: &HighlightTheme, palette: &Palette) -> HighlightTheme {
    let mode = usize::from(palette.is_dark);
    let color = |pair: [u32; 2]| json!({ "color": hex(rgb(pair[mode]).into()) });
    let clear = hex(palette.background.opacity(0.));
    let mut theme = serde_json::to_value(base).expect("a highlight theme serializes");
    let style = &mut theme["style"];
    style["editor.background"] = clear.clone();
    style["editor.gutter.background"] = clear.clone();
    style["editor.active_line.background"] = clear;
    style["editor.foreground"] = hex(palette.foreground);
    style["editor.line_number"] = hex(palette.muted_foreground.opacity(LINE_NUMBER_OPACITY));
    style["editor.active_line_number"] = hex(palette.muted_foreground.opacity(LINE_NUMBER_OPACITY));
    style["syntax"] = json!({
        "string": color(SYNTAX_STRING),
        "string.escape": color(SYNTAX_CONSTANT),
        "number": color(SYNTAX_CONSTANT),
        "boolean": color(SYNTAX_CONSTANT),
        "constant": color(SYNTAX_CONSTANT),
        "property": color(SYNTAX_KEY),
        "comment": color(SYNTAX_COMMENT),
        "keyword": color(SYNTAX_KEYWORD),
        "function": color(SYNTAX_FUNCTION),
        "type": color(SYNTAX_TYPE),
        "constructor": color(SYNTAX_TYPE),
        "tag": color(SYNTAX_KEY),
        "attribute": color(SYNTAX_CONSTANT),
    });

    serde_json::from_value(theme).expect("the edited highlight theme still reads")
}

fn hex(color: Hsla) -> Value {
    serde_json::to_value(color).expect("a color serializes")
}
