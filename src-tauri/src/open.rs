use std::env;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::file_kind::{PASCAL_EXTENSIONS, RUNNABLE_EXTENSIONS, has_extension, is_text};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub trait Opener: Send + Sync {
    fn id(&self) -> &'static str;
    fn label_key(&self, path: &Path) -> &'static str;
    fn handles(&self, path: &Path) -> bool;
    fn command(&self, path: &Path, line: Option<u64>) -> Command;

    /// An editor the user may pick to open text files with by default.
    fn is_editor(&self) -> bool {
        false
    }

    fn takes_line(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenerInfo {
    pub id: &'static str,
    pub label_key: &'static str,
    pub is_editor: bool,
    pub takes_line: bool,
}

pub struct Openers(Vec<Box<dyn Opener>>);

impl Openers {
    pub fn detect() -> Self {
        let mut openers: Vec<Box<dyn Opener>> = Vec::new();

        if let Some(program) = rad_studio() {
            openers.push(Box::new(RadStudio(program)));
        }

        if let Some(program) = vs_code() {
            openers.push(Box::new(VsCode(program)));
        }

        if let Some(program) = existing(&[local_app_data().join(r"Programs\Zed\bin\zed.exe")]) {
            openers.push(Box::new(Zed(program)));
        }

        if let Some(program) = existing(&[program_files().join(r"Notepad++\notepad++.exe")]) {
            openers.push(Box::new(NotepadPlusPlus(program)));
        }

        openers.push(Box::new(Notepad));
        openers.push(Box::new(SystemDefault));
        openers.push(Box::new(RunAsAdministrator));

        if let Some(program) = existing(&[local_app_data().join(r"Microsoft\WindowsApps\wt.exe")]) {
            openers.push(Box::new(TerminalHere(program)));
        }

        openers.push(Box::new(RevealInExplorer));
        Openers(openers)
    }

    pub fn for_path(&self, path: &Path) -> Vec<OpenerInfo> {
        self.0
            .iter()
            .filter(|opener| opener.handles(path))
            .map(|opener| OpenerInfo {
                id: opener.id(),
                label_key: opener.label_key(path),
                is_editor: opener.is_editor(),
                takes_line: opener.takes_line(),
            })
            .collect()
    }

    pub fn open(&self, id: &str, path: &Path, line: Option<u64>) -> Result<(), String> {
        let opener = self
            .0
            .iter()
            .find(|opener| opener.id() == id && opener.handles(path))
            .ok_or_else(|| "no-opener".to_owned())?;

        opener
            .command(path, line)
            .spawn()
            .map(|_| ())
            .map_err(|error| {
                eprintln!("{id} {}: {error}", path.display());
                "launch-failed".to_owned()
            })
    }
}

struct RadStudio(PathBuf);

impl Opener for RadStudio {
    fn is_editor(&self) -> bool {
        true
    }

    fn id(&self) -> &'static str {
        "rad-studio"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "rad-studio"
    }

    fn handles(&self, path: &Path) -> bool {
        has_extension(path, PASCAL_EXTENSIONS)
    }

    fn command(&self, path: &Path, _line: Option<u64>) -> Command {
        let mut command = Command::new(&self.0);
        command.arg(path);
        command
    }
}

struct VsCode(PathBuf);

impl Opener for VsCode {
    fn is_editor(&self) -> bool {
        true
    }

    fn takes_line(&self) -> bool {
        true
    }

    fn id(&self) -> &'static str {
        "vs-code"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "vs-code"
    }

    fn handles(&self, path: &Path) -> bool {
        is_text(path)
    }

    fn command(&self, path: &Path, line: Option<u64>) -> Command {
        let mut command = Command::new(&self.0);
        command
            .arg("--goto")
            .arg(format!("{}:{}", path.display(), line.unwrap_or(1)));
        command
    }
}

struct Zed(PathBuf);

impl Opener for Zed {
    fn is_editor(&self) -> bool {
        true
    }

    fn takes_line(&self) -> bool {
        true
    }

    fn id(&self) -> &'static str {
        "zed"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "zed"
    }

    fn handles(&self, path: &Path) -> bool {
        is_text(path)
    }

    fn command(&self, path: &Path, line: Option<u64>) -> Command {
        let mut command = Command::new(&self.0);
        command
            .arg(format!("{}:{}", path.display(), line.unwrap_or(1)))
            .creation_flags(CREATE_NO_WINDOW);
        command
    }
}

struct NotepadPlusPlus(PathBuf);

impl Opener for NotepadPlusPlus {
    fn is_editor(&self) -> bool {
        true
    }

    fn takes_line(&self) -> bool {
        true
    }

    fn id(&self) -> &'static str {
        "notepad-plus-plus"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "notepad-plus-plus"
    }

    fn handles(&self, path: &Path) -> bool {
        is_text(path)
    }

    fn command(&self, path: &Path, line: Option<u64>) -> Command {
        let mut command = Command::new(&self.0);
        command.arg(format!("-n{}", line.unwrap_or(1))).arg(path);
        command
    }
}

struct SystemDefault;

impl Opener for SystemDefault {
    fn id(&self) -> &'static str {
        "default"
    }

    fn label_key(&self, path: &Path) -> &'static str {
        if has_extension(path, RUNNABLE_EXTENSIONS) || has_extension(path, &["lnk"]) {
            return "run";
        }

        "default"
    }

    fn handles(&self, _path: &Path) -> bool {
        true
    }

    fn command(&self, path: &Path, _line: Option<u64>) -> Command {
        let mut command = Command::new("explorer.exe");
        command.arg(path);
        command
    }
}

struct RunAsAdministrator;

impl Opener for RunAsAdministrator {
    fn id(&self) -> &'static str {
        "run-as-administrator"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "run-as-administrator"
    }

    fn handles(&self, path: &Path) -> bool {
        has_extension(path, RUNNABLE_EXTENSIONS)
    }

    fn command(&self, path: &Path, _line: Option<u64>) -> Command {
        let quoted = powershell_quoted(&path.display().to_string());
        let mut command = Command::new("powershell.exe");

        command
            .args(["-NoProfile", "-Command"])
            .arg(format!("Start-Process -FilePath '{quoted}' -Verb RunAs"))
            .creation_flags(CREATE_NO_WINDOW);
        command
    }
}

/// PowerShell ends a single-quoted string at a curly quote too, so every kind is doubled.
fn powershell_quoted(text: &str) -> String {
    const QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'];
    text.chars()
        .flat_map(|character| {
            let count = if QUOTES.contains(&character) { 2 } else { 1 };
            std::iter::repeat_n(character, count)
        })
        .collect()
}

struct Notepad;

impl Opener for Notepad {
    fn is_editor(&self) -> bool {
        true
    }

    fn id(&self) -> &'static str {
        "notepad"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "notepad"
    }

    fn handles(&self, path: &Path) -> bool {
        is_text(path)
    }

    fn command(&self, path: &Path, _line: Option<u64>) -> Command {
        let mut command = Command::new("notepad.exe");
        command.arg(path);
        command
    }
}

struct TerminalHere(PathBuf);

impl Opener for TerminalHere {
    fn id(&self) -> &'static str {
        "terminal"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "terminal"
    }

    fn handles(&self, path: &Path) -> bool {
        path.parent().is_some()
    }

    fn command(&self, path: &Path, _line: Option<u64>) -> Command {
        let mut command = Command::new(&self.0);
        command.arg("-d").arg(path.parent().unwrap_or(path));
        command
    }
}

struct RevealInExplorer;

impl Opener for RevealInExplorer {
    fn id(&self) -> &'static str {
        "reveal"
    }

    fn label_key(&self, _path: &Path) -> &'static str {
        "reveal"
    }

    fn handles(&self, _path: &Path) -> bool {
        true
    }

    fn command(&self, path: &Path, _line: Option<u64>) -> Command {
        let mut command = Command::new("explorer.exe");
        // Explorer only accepts `/select,"path"`; Rust's own quoting of `.arg` breaks it.
        command.raw_arg(format!("/select,\"{}\"", path.display()));
        command
    }
}

fn program_files() -> PathBuf {
    env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

fn local_app_data() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|candidate| candidate.is_file())
        .cloned()
}

fn vs_code() -> Option<PathBuf> {
    existing(&[
        local_app_data().join(r"Programs\Microsoft VS Code\Code.exe"),
        program_files().join(r"Microsoft VS Code\Code.exe"),
    ])
}

fn rad_studio() -> Option<PathBuf> {
    let studio = PathBuf::from(r"C:\Program Files (x86)\Embarcadero\Studio");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(studio)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .collect();

    versions.sort_by(|left, right| version_of(right).total_cmp(&version_of(left)));
    versions
        .into_iter()
        .map(|version| version.join(r"bin\bds.exe"))
        .find(|program| program.is_file())
}

fn version_of(folder: &Path) -> f64 {
    folder
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.parse().ok())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_every_quote_powershell_ends_a_string_at() {
        assert_eq!(powershell_quoted("a'b\u{2019}c"), "a''b\u{2019}\u{2019}c");
    }

    fn openers() -> Openers {
        Openers(vec![
            Box::new(RadStudio(PathBuf::from("bds.exe"))),
            Box::new(VsCode(PathBuf::from("Code.exe"))),
            Box::new(SystemDefault),
            Box::new(RunAsAdministrator),
            Box::new(RevealInExplorer),
        ])
    }

    fn ids(path: &str) -> Vec<&'static str> {
        openers()
            .for_path(Path::new(path))
            .into_iter()
            .map(|opener| opener.id)
            .collect()
    }

    #[test]
    fn offers_openers_by_extension_with_the_editor_first() {
        assert_eq!(
            ids("Unit1.pas"),
            ["rad-studio", "vs-code", "default", "reveal"]
        );
        assert_eq!(ids("App.tsx"), ["vs-code", "default", "reveal"]);
        assert_eq!(
            ids("Code.exe"),
            ["default", "run-as-administrator", "reveal"]
        );
        assert_eq!(ids("contract.pdf"), ["default", "reveal"]);
    }

    #[test]
    fn names_running_a_program_as_running() {
        let openers = openers();

        assert_eq!(openers.for_path(Path::new("setup.exe"))[0].label_key, "run");
        assert_eq!(openers.for_path(Path::new("a.pdf"))[0].label_key, "default");
    }

    #[test]
    fn refuses_an_opener_that_does_not_handle_the_file() {
        assert!(
            openers()
                .open("rad-studio", Path::new("a.pdf"), None)
                .is_err()
        );
    }

    #[test]
    fn falls_back_to_notepad_without_an_editor() {
        let openers = Openers(vec![Box::new(Notepad), Box::new(SystemDefault)]);

        assert_eq!(openers.for_path(Path::new("a.ts"))[0].id, "notepad");
    }

    #[test]
    fn zed_jumps_to_the_line() {
        let command = Zed(PathBuf::from("zed.exe")).command(Path::new(r"C:\a\b.ts"), Some(7));
        let arguments: Vec<_> = command.get_args().collect();

        assert_eq!(arguments, [r"C:\a\b.ts:7"]);
    }

    #[test]
    fn vs_code_jumps_to_the_line() {
        let command = VsCode(PathBuf::from("Code.exe")).command(Path::new(r"C:\a\b.ts"), Some(42));
        let arguments: Vec<_> = command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();

        assert_eq!(arguments, ["--goto", r"C:\a\b.ts:42"]);
    }
}
