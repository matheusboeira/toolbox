use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    All,
    Apps,
    Documents,
    Code,
}

pub const APP_EXTENSIONS: &[&str] = &["exe", "lnk", "msi", "bat", "cmd", "ps1", "appref-ms", "url"];

pub const DOCUMENT_EXTENSIONS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "rtf", "txt", "md", "csv",
    "epub",
];

pub const CODE_EXTENSIONS: &[&str] = &[
    "ts",
    "tsx",
    "js",
    "jsx",
    "mjs",
    "cjs",
    "json",
    "jsonc",
    "css",
    "scss",
    "html",
    "vue",
    "svelte",
    "rs",
    "toml",
    "go",
    "py",
    "rb",
    "php",
    "java",
    "kt",
    "kts",
    "cs",
    "fs",
    "vb",
    "c",
    "h",
    "cpp",
    "hpp",
    "cc",
    "swift",
    "dart",
    "lua",
    "sql",
    "sh",
    "ps1",
    "psm1",
    "bat",
    "cmd",
    "yml",
    "yaml",
    "xml",
    "ini",
    "cfg",
    "conf",
    "env",
    "gradle",
    "pas",
    "dpr",
    "dpk",
    "dfm",
    "dproj",
    "groupproj",
    "inc",
    "lpr",
    "lfm",
    "md",
    "txt",
    "csv",
    "log",
    "gitignore",
    "nsh",
];

pub const PASCAL_EXTENSIONS: &[&str] = &[
    "pas",
    "dpr",
    "dpk",
    "dfm",
    "dproj",
    "groupproj",
    "inc",
    "lpr",
    "lfm",
];

pub const RUNNABLE_EXTENSIONS: &[&str] = &["exe", "msi", "bat", "cmd"];

impl FileKind {
    pub fn includes(self, path: &Path) -> bool {
        match self {
            FileKind::All => true,
            FileKind::Apps => has_extension(path, APP_EXTENSIONS),
            FileKind::Documents => has_extension(path, DOCUMENT_EXTENSIONS),
            FileKind::Code => has_extension(path, CODE_EXTENSIONS),
        }
    }
}

pub fn is_text(path: &Path) -> bool {
    has_extension(path, CODE_EXTENSIONS)
}

pub fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };

    extensions
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_files_by_extension_ignoring_case() {
        assert!(FileKind::Apps.includes(Path::new(r"C:\Program Files\Code\Code.EXE")));
        assert!(FileKind::Documents.includes(Path::new("contract.pdf")));
        assert!(FileKind::Code.includes(Path::new("Unit1.pas")));
        assert!(!FileKind::Code.includes(Path::new("photo.png")));
        assert!(FileKind::All.includes(Path::new("photo.png")));
    }

    #[test]
    fn a_file_without_extension_is_no_kind() {
        assert!(!FileKind::Code.includes(Path::new("Makefile")));
        assert!(!is_text(Path::new("LICENSE")));
    }
}
