use crate::open::OpenerInfo;

/// Where the user's pick of editor is kept, so every page opens files in it first.
pub const PREFERRED_EDITOR_KEY: &str = "toolbox.openers.editor";

/// Editors offered even when missing, so the user sees they could open files there.
const KNOWN_EDITORS: [&str; 2] = ["vs-code", "zed"];

/// The openers of a file with the editor the user picked first, when it opens this file.
pub fn preferring(mut openers: Vec<OpenerInfo>, editor: Option<&str>) -> Vec<OpenerInfo> {
    if let Some(index) = openers.iter().position(|opener| Some(opener.id) == editor) {
        let preferred = openers.remove(index);
        openers.insert(0, preferred);
    }
    openers
}

/// The known editors missing from a file's openers. A file no editor opens (not text) lacks none.
pub fn missing_editors(openers: &[OpenerInfo]) -> Vec<OpenerInfo> {
    if !openers.iter().any(|opener| opener.is_editor) {
        return Vec::new();
    }
    KNOWN_EDITORS
        .into_iter()
        .filter(|id| !openers.iter().any(|opener| opener.id == *id))
        .map(|id| OpenerInfo {
            id,
            label_key: id,
            is_editor: true,
            takes_line: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opener(id: &'static str, is_editor: bool) -> OpenerInfo {
        OpenerInfo {
            id,
            label_key: id,
            is_editor,
            takes_line: false,
        }
    }

    fn ids(openers: &[OpenerInfo]) -> Vec<&'static str> {
        openers.iter().map(|opener| opener.id).collect()
    }

    #[test]
    fn puts_the_picked_editor_first_when_it_opens_the_file() {
        let text = vec![
            opener("vs-code", true),
            opener("zed", true),
            opener("default", false),
        ];

        assert_eq!(
            ids(&preferring(text.clone(), Some("zed"))),
            ["zed", "vs-code", "default"]
        );
        assert_eq!(ids(&preferring(text, None)), ["vs-code", "zed", "default"]);
        assert_eq!(
            ids(&preferring(vec![opener("default", false)], Some("zed"))),
            ["default"]
        );
    }

    #[test]
    fn lists_the_editors_a_text_file_lacks() {
        let with_code = [
            opener("vs-code", true),
            opener("notepad", true),
            opener("default", false),
        ];

        assert_eq!(ids(&missing_editors(&with_code)), ["zed"]);
        assert_eq!(
            ids(&missing_editors(&[opener("notepad", true)])),
            ["vs-code", "zed"]
        );
        assert!(missing_editors(&[opener("default", false)]).is_empty());
    }
}
