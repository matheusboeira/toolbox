use serde::{Deserialize, Serialize};

use crate::urls::path_of;

pub const PROJECT_FOLDERS_KEY: &str = "toolbox.debugger.projectFolders";
const WEBPACK_SCHEME: &str = "webpack://";

/// Where the files a page at `origin` serves live on disk; saving needs `is_editable`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFolder {
    pub origin: String,
    pub folder: String,
    pub is_editable: bool,
}

/// The file's path relative to the project folder: Vite serves files by that path, webpack names them after it.
pub fn project_path(source_url: &str) -> Option<String> {
    let path = match source_url.strip_prefix(WEBPACK_SCHEME) {
        Some(rest) => {
            let after_name = &rest[rest.find('/')? + 1..];
            after_name
                .strip_prefix("./")
                .unwrap_or(after_name)
                .to_owned()
        }
        None => path_of(source_url).trim_start_matches('/').to_owned(),
    };
    let without_query = path.split(['?', '#']).next().unwrap_or_default();
    (!without_query.is_empty() && !without_query.contains("://")).then(|| without_query.to_owned())
}

pub fn folder_name(folder: &str) -> &str {
    folder
        .split(['\\', '/'])
        .rfind(|part| !part.is_empty())
        .unwrap_or(folder)
}

fn slashed(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_owned()
}

/// Windows paths compare without case, as the file system does.
pub fn relative_to(folder: &str, path: &str) -> Option<String> {
    let root = format!("{}/", slashed(folder));
    let file = slashed(path);
    let is_inside = file
        .get(..root.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(&root));
    is_inside.then(|| file[root.len()..].to_owned())
}

/// shortcut: the address assumes the dev server serves a file by its path in the project, as Vite does; webpack's
/// `webpack://` names would need their own mapping.
pub fn disk_url(origin: &str, relative: &str) -> String {
    let path: Vec<String> = relative.split('/').map(encode_component).collect();
    format!("{origin}/{}", path.join("/"))
}

/// Where the file a page address names lives in the project folder, the reverse of `disk_url`.
pub fn disk_path_of(folder: &str, url: &str) -> Option<String> {
    project_path(url).map(|relative| format!("{}/{relative}", slashed(folder)))
}

/// What JavaScript's `encodeURIComponent` leaves as it is.
fn encode_component(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => (byte as char).to_string(),
            b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_path_vite_serves_a_file_at() {
        assert_eq!(
            project_path("http://localhost:9090/src/pages/sign-in.form.tsx?t=1712").as_deref(),
            Some("src/pages/sign-in.form.tsx")
        );
        assert_eq!(
            project_path("http://localhost:9090/src/my%20page.tsx").as_deref(),
            Some("src/my page.tsx")
        );
    }

    #[test]
    fn drops_the_webpack_prefix() {
        assert_eq!(
            project_path("webpack:///./src/app/app.component.ts").as_deref(),
            Some("src/app/app.component.ts")
        );
        assert_eq!(
            project_path("webpack://shop/src/app/cart.service.ts").as_deref(),
            Some("src/app/cart.service.ts")
        );
    }

    #[test]
    fn finds_no_path_for_a_bare_origin() {
        assert_eq!(project_path("http://localhost:4200/"), None);
    }

    #[test]
    fn names_the_folder_by_its_last_part() {
        assert_eq!(folder_name(r"C:\Projects\toolbox\"), "toolbox");
        assert_eq!(folder_name("/home/me/app"), "app");
    }

    #[test]
    fn takes_the_path_inside_the_folder_ignoring_case_and_slashes() {
        assert_eq!(
            relative_to(r"C:\Projects\App", r"c:\projects\app\src\main.tsx").as_deref(),
            Some("src/main.tsx")
        );
        assert_eq!(
            relative_to(r"C:\Projects\app", r"C:\Projects\application\main.tsx"),
            None
        );
    }

    #[test]
    fn serves_a_file_by_its_project_path_and_back() {
        let url = disk_url("http://localhost:5173", "src/sign in.tsx");
        assert_eq!(url, "http://localhost:5173/src/sign%20in.tsx");
        assert_eq!(
            disk_path_of(r"C:\Projects\app\", &format!("{url}?t=1")).as_deref(),
            Some("C:/Projects/app/src/sign in.tsx")
        );
    }
}
