//! Self-update of the portable exe from the repository's latest GitHub release: the release carries `toolbox.exe` and
//! `toolbox.exe.sha256`.

use std::{
    fs::{self, File},
    io::{self, Read as _, Write as _},
    path::{Path, PathBuf},
};

use serde::Deserialize;
use sha2::{Digest as _, Sha256};

const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/matheusboeira/toolbox/releases/latest";
/// Points the check at another server's release JSON, to try an update without publishing one.
pub const RELEASE_URL_VARIABLE: &str = "TOOLBOX_UPDATE_URL";
const EXE_ASSET: &str = "toolbox.exe";
const HASH_ASSET: &str = "toolbox.exe.sha256";
const DOWNLOAD_BUFFER_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    exe_url: String,
    hash_url: String,
}

/// Where the running exe goes while the new one takes its name; Windows lets a running exe be renamed, not replaced.
fn old_path(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}

fn new_path(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}

/// `1.10.0` is newer than `1.9.2`; a tag may start with `v`. Anything that is not three numbers is never newer.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (version_parts(candidate), version_parts(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

fn version_parts(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(str::parse);
    let parsed = [
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ];
    parts.next().is_none().then_some(parsed)
}

fn release_of(json: &str) -> Result<Release, String> {
    let release: GithubRelease = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let url_of = |name: &str| {
        release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
            .ok_or_else(|| format!("the release has no {name}"))
    };
    Ok(Release {
        version: release.tag_name.trim_start_matches('v').to_owned(),
        exe_url: url_of(EXE_ASSET)?,
        hash_url: url_of(HASH_ASSET)?,
    })
}

/// The latest release when it is newer than `current_version`.
pub fn newer_release(current_version: &str) -> Result<Option<Release>, String> {
    let url = std::env::var(RELEASE_URL_VARIABLE).unwrap_or_else(|_| LATEST_RELEASE_URL.to_owned());
    let json = ureq::get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| error.to_string())?
        .into_body()
        .read_to_string()
        .map_err(|error| error.to_string())?;
    let release = release_of(&json)?;
    Ok(is_newer(&release.version, current_version).then_some(release))
}

/// Downloads the release next to `exe`, checks its hash, then puts it in `exe`'s place: the next start runs it.
pub fn install(release: &Release, exe: &Path) -> Result<(), String> {
    let expected = expected_hash(&release.hash_url)?;
    let downloaded = new_path(exe);
    let actual = download(&release.exe_url, &downloaded).map_err(|error| error.to_string())?;
    if actual != expected {
        fs::remove_file(&downloaded).map_err(|error| error.to_string())?;
        return Err(format!(
            "the download's SHA-256 is {actual}, the release says {expected}"
        ));
    }
    swap(exe, &downloaded).map_err(|error| error.to_string())
}

/// The file holds the hash first, as `sha256sum` and `Get-FileHash` write it.
fn expected_hash(url: &str) -> Result<String, String> {
    let text = ureq::get(url)
        .call()
        .map_err(|error| error.to_string())?
        .into_body()
        .read_to_string()
        .map_err(|error| error.to_string())?;
    text.split_whitespace()
        .next()
        .map(str::to_lowercase)
        .ok_or_else(|| "the hash file is empty".to_owned())
}

/// Streams to `path` and returns the SHA-256 of what it wrote, in lowercase hex.
fn download(url: &str, path: &Path) -> io::Result<String> {
    let response = ureq::get(url).call().map_err(io::Error::other)?;
    let mut reader = response.into_body().into_reader();
    let mut file = File::create(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; DOWNLOAD_BUFFER_BYTES];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    file.sync_all()?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Moves the running exe aside and the new one into its name, putting the old one back if the second move fails.
fn swap(exe: &Path, new: &Path) -> io::Result<()> {
    let old = old_path(exe);
    remove_if_present(&old)?;
    fs::rename(exe, &old)?;
    if let Err(error) = fs::rename(new, exe) {
        fs::rename(&old, exe)?;
        return Err(error);
    }
    Ok(())
}

/// The exe an update moved aside, once the new one runs.
pub fn remove_leftovers(exe: &Path) -> io::Result<()> {
    remove_if_present(&old_path(exe))?;
    remove_if_present(&new_path(exe))
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_by_number() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("1.10.0", "1.9.2"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
        assert!(!is_newer("0.2", "0.1.0"));
        assert!(!is_newer("0.2.0-beta", "0.1.0"));
    }

    #[test]
    fn reads_the_version_and_both_assets_of_a_release() {
        let json = r#"{"tag_name": "v0.2.0", "assets": [
            {"name": "toolbox.exe.sha256", "browser_download_url": "https://x/hash"},
            {"name": "toolbox.exe", "browser_download_url": "https://x/exe"}
        ]}"#;

        let release = release_of(json).unwrap();

        assert_eq!(release.version, "0.2.0");
        assert_eq!(
            (release.exe_url.as_str(), release.hash_url.as_str()),
            ("https://x/exe", "https://x/hash")
        );
        assert!(release_of(r#"{"tag_name": "v0.2.0", "assets": []}"#).is_err());
    }

    #[test]
    fn swaps_the_new_exe_into_place_and_cleans_up_after() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("toolbox.exe");
        fs::write(&exe, "old").unwrap();
        fs::write(new_path(&exe), "new").unwrap();

        swap(&exe, &new_path(&exe)).unwrap();

        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(fs::read_to_string(old_path(&exe)).unwrap(), "old");
        remove_leftovers(&exe).unwrap();
        assert!(!old_path(&exe).exists());
        remove_leftovers(&exe).unwrap();
    }

    #[test]
    fn puts_the_running_exe_back_when_the_new_one_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("toolbox.exe");
        fs::write(&exe, "old").unwrap();

        assert!(swap(&exe, &new_path(&exe)).is_err());

        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
    }
}
