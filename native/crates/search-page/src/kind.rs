use gpui::Hsla;
use gpui_kit_assets::IconName;
use toolbox_core::file_kind;
use toolbox_theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    App,
    Document,
    Code,
    Archive,
    Media,
    Other,
}

/// `file_kind.rs`'s lists, where an extension in two lists (a .bat is a program and a script) takes the first kind
/// here, plus archives and media, which the Rust search does not search by.
const EXTENSIONS: &[(FileKind, &[&str])] = &[
    (FileKind::App, file_kind::APP_EXTENSIONS),
    (FileKind::Document, file_kind::DOCUMENT_EXTENSIONS),
    (FileKind::Code, file_kind::CODE_EXTENSIONS),
    (
        FileKind::Archive,
        &[
            "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "iso", "cab",
        ],
    ),
    (
        FileKind::Media,
        &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg", "tif", "tiff", "heic", "mp3",
            "wav", "flac", "ogg", "m4a", "mp4", "mkv", "avi", "mov", "webm",
        ],
    ),
];

pub fn extension_of(name: &str) -> String {
    name.rfind('.')
        .map_or_else(String::new, |dot| name[dot + 1..].to_lowercase())
}

pub fn file_kind_of(name: &str) -> FileKind {
    let extension = extension_of(name);

    EXTENSIONS
        .iter()
        .find(|(_, extensions)| extensions.contains(&extension.as_str()))
        .map_or(FileKind::Other, |(kind, _)| *kind)
}

impl FileKind {
    /// The tint behind the badge and its text, `bg-kind-*/20 text-kind-*` in the web UI.
    pub fn tones(self, palette: &Palette) -> (Hsla, Hsla) {
        let color = match self {
            Self::App => palette.kind_app,
            Self::Document => palette.kind_document,
            Self::Code => palette.kind_code,
            Self::Archive => palette.kind_archive,
            Self::Media => palette.kind_media,
            Self::Other => return (palette.muted, palette.muted_foreground),
        };

        (color.opacity(toolbox_theme::TINT_STRONG), color)
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::App => IconName::AppWindow,
            Self::Document => IconName::FileText,
            Self::Code => IconName::FileCode,
            Self::Archive => IconName::FileArchive,
            Self::Media => IconName::FileImage,
            Self::Other => IconName::File,
        }
    }

    /// `other` is a plural category in pt-BR.json, so its label is under another key.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::App => "search.kinds.app",
            Self::Document => "search.kinds.document",
            Self::Code => "search.kinds.code",
            Self::Archive => "search.kinds.archive",
            Self::Media => "search.kinds.media",
            Self::Other => "search.kinds.unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_kind_by_the_extension_ignoring_case() {
        assert_eq!(file_kind_of("Setup.EXE"), FileKind::App);
        assert_eq!(file_kind_of("contrato.pdf"), FileKind::Document);
        assert_eq!(file_kind_of("uPedido.pas"), FileKind::Code);
        assert_eq!(file_kind_of("backup.tar.gz"), FileKind::Archive);
        assert_eq!(file_kind_of("logo.png"), FileKind::Media);
        assert_eq!(file_kind_of("README"), FileKind::Other);
    }

    #[test]
    fn takes_the_first_kind_for_an_extension_in_two_lists() {
        assert_eq!(file_kind_of("build.bat"), FileKind::App);
        assert_eq!(file_kind_of("notes.md"), FileKind::Document);
    }

    #[test]
    fn reads_the_extension_after_the_last_dot_a_dotfile_included() {
        assert_eq!(extension_of("vitest.setup.ts"), "ts");
        assert_eq!(extension_of(".gitignore"), "gitignore");
        assert_eq!(extension_of("Makefile"), "");
    }
}
