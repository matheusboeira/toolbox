use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tungstenite::{Message, WebSocket};

/// How long a read waits before the loop looks for messages to send.
const READ_WAIT: Duration = Duration::from_millis(20);

/// A browser that has not written its port by then is taken as failed to start.
const LAUNCH_WAIT: Duration = Duration::from_secs(20);

const LAUNCH_POLL: Duration = Duration::from_millis(100);

const RUNNING_CHECK_WAIT: Duration = Duration::from_millis(300);

const PORT_FILE: &str = "DevToolsActivePort";

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Browser {
    Edge,
    Chrome,
}

/// `Main` is the user's own browser profile, which asks before each connection; `Dedicated` is one the app
/// starts itself with remote debugging on, which does not ask.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    Main,
    Dedicated,
}

impl Browser {
    pub fn main_user_data(self, local_app_data: &Path) -> PathBuf {
        match self {
            Browser::Edge => local_app_data.join(r"Microsoft\Edge\User Data"),
            Browser::Chrome => local_app_data.join(r"Google\Chrome\User Data"),
        }
    }

    pub fn dedicated_user_data(self, app_data: &Path) -> PathBuf {
        app_data.join("browser-profiles").join(match self {
            Browser::Edge => "edge",
            Browser::Chrome => "chrome",
        })
    }

    /// shortcut: only the default install folders are looked at, not the registry; read `App Paths` if a
    /// browser installed elsewhere turns up.
    fn executable_candidates(self, folders: &InstallFolders) -> Vec<PathBuf> {
        let (vendor, name) = match self {
            Browser::Edge => (r"Microsoft\Edge", "msedge.exe"),
            Browser::Chrome => (r"Google\Chrome", "chrome.exe"),
        };

        [
            &folders.program_files_x86,
            &folders.program_files,
            &folders.local_app_data,
        ]
        .into_iter()
        .flatten()
        .map(|folder| folder.join(vendor).join("Application").join(name))
        .collect()
    }
}

/// Windows' install folders, from the environment; any may be missing.
pub struct InstallFolders {
    pub program_files: Option<PathBuf>,
    pub program_files_x86: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
}

impl InstallFolders {
    pub fn from_environment() -> Self {
        let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);

        Self {
            program_files: folder("ProgramFiles"),
            program_files_x86: folder("ProgramFiles(x86)"),
            local_app_data: folder("LOCALAPPDATA"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum DebugEvent {
    Message { text: String },
    Closed,
}

/// The way to the socket of the connected browser, if any; replacing it closes the older connection.
#[derive(Default)]
pub struct DebugConnection(Mutex<Option<Sender<String>>>);

impl DebugConnection {
    pub fn send(&self, text: String) -> Result<(), String> {
        let outgoing = self.0.lock().map_err(|_| "unknown".to_owned())?;

        outgoing
            .as_ref()
            .and_then(|outgoing| outgoing.send(text).ok())
            .ok_or_else(|| "not-connected".to_owned())
    }

    pub fn replace(&self, outgoing: Option<Sender<String>>) {
        if let Ok(mut current) = self.0.lock() {
            *current = outgoing;
        }
    }
}

/// Chromium writes the port on the first line and the browser's socket path on the second, while remote
/// debugging is on (`edge://inspect/#remote-debugging`, or the `--remote-debugging-port` the app starts it with).
pub fn socket_address(user_data: &Path) -> Result<(u16, String), String> {
    fs::read_to_string(user_data.join(PORT_FILE))
        .ok()
        .and_then(|text| parse_port_file(&text))
        .ok_or_else(|| "debugging-off".to_owned())
}

fn parse_port_file(text: &str) -> Option<(u16, String)> {
    let mut lines = text.lines();
    let port = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();

    path.starts_with('/').then(|| (port, path.to_owned()))
}

/// Starts the browser on its own profile unless it is already running there, and waits until it can be
/// connected to. Port 0 lets the browser pick a free port, which it writes to the port file.
pub fn launch(
    browser: Browser,
    user_data: &Path,
    url: Option<&str>,
    folders: &InstallFolders,
) -> Result<(), String> {
    if is_running(user_data) {
        return Ok(());
    }

    let _ = fs::remove_file(user_data.join(PORT_FILE));
    let executable = browser
        .executable_candidates(folders)
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| "browser-not-found".to_owned())?;

    Command::new(executable)
        .args(launch_arguments(user_data, url))
        .spawn()
        .map_err(|_| "launch-failed".to_owned())?;
    wait_for_port_file(user_data)
}

/// A port file left by a browser that crashed names a port nothing listens on.
fn is_running(user_data: &Path) -> bool {
    socket_address(user_data).is_ok_and(|(port, _)| {
        TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            RUNNING_CHECK_WAIT,
        )
        .is_ok()
    })
}

fn launch_arguments(user_data: &Path, url: Option<&str>) -> Vec<OsString> {
    let mut user_data_argument = OsString::from("--user-data-dir=");
    user_data_argument.push(user_data);

    let mut arguments = vec![
        OsString::from("--remote-debugging-port=0"),
        user_data_argument,
        OsString::from("--no-first-run"),
        OsString::from("--no-default-browser-check"),
    ];
    arguments.extend(url.map(OsString::from));
    arguments
}

fn wait_for_port_file(user_data: &Path) -> Result<(), String> {
    let deadline = Instant::now() + LAUNCH_WAIT;

    while Instant::now() < deadline {
        if socket_address(user_data).is_ok() {
            return Ok(());
        }
        thread::sleep(LAUNCH_POLL);
    }
    Err("launch-timeout".to_owned())
}

/// Blocks until the browser accepts, which waits for the user to allow the connection.
pub fn connect(port: u16, path: &str) -> Result<WebSocket<TcpStream>, String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|_| "debugging-off".to_owned())?;
    let (socket, _) = tungstenite::client(format!("ws://127.0.0.1:{port}{path}"), stream)
        .map_err(|_| "connection-refused".to_owned())?;

    // Set after the handshake: a timeout during it would end the wait for the user's answer.
    socket
        .get_ref()
        .set_read_timeout(Some(READ_WAIT))
        .map_err(|_| "unknown".to_owned())?;
    Ok(socket)
}

/// Runs until the socket closes or every sender of `outgoing` is dropped.
pub fn pump(
    socket: &mut WebSocket<TcpStream>,
    outgoing: &Receiver<String>,
    emit: &dyn Fn(DebugEvent),
) {
    while send_waiting(socket, outgoing) {
        match socket.read() {
            Ok(Message::Text(text)) => emit(DebugEvent::Message {
                text: text.to_string(),
            }),
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }

    emit(DebugEvent::Closed);
}

fn send_waiting(socket: &mut WebSocket<TcpStream>, outgoing: &Receiver<String>) -> bool {
    loop {
        match outgoing.try_recv() {
            Ok(text) => {
                if socket.send(Message::text(text)).is_err() {
                    return false;
                }
            }
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                let _ = socket.close(None);
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::mpsc::channel;
    use std::thread;

    use super::*;

    #[test]
    fn reads_the_port_and_path_chromium_writes() {
        let text = "9222\n/devtools/browser/abc-123\n";

        assert_eq!(
            parse_port_file(text),
            Some((9222, "/devtools/browser/abc-123".to_owned()))
        );
        assert_eq!(parse_port_file("9222\n"), None);
        assert_eq!(parse_port_file("port\n/devtools/browser/x"), None);
    }

    #[test]
    fn says_debugging_is_off_without_the_port_file() {
        let folder = tempfile::tempdir().unwrap();
        let user_data = Browser::Edge.main_user_data(folder.path());

        assert_eq!(socket_address(&user_data).unwrap_err(), "debugging-off");

        fs::create_dir_all(&user_data).unwrap();
        fs::write(
            user_data.join("DevToolsActivePort"),
            "1234\r\n/devtools/browser/b\r\n",
        )
        .unwrap();

        assert_eq!(
            socket_address(&user_data).unwrap(),
            (1234, "/devtools/browser/b".to_owned())
        );
    }

    #[test]
    fn starts_the_browser_on_its_own_profile_with_a_free_port() {
        let user_data = Path::new(r"C:\Data\browser-profiles\edge");

        assert_eq!(
            launch_arguments(user_data, Some("http://localhost:4200")),
            [
                "--remote-debugging-port=0",
                r"--user-data-dir=C:\Data\browser-profiles\edge",
                "--no-first-run",
                "--no-default-browser-check",
                "http://localhost:4200",
            ]
            .map(OsString::from)
        );
    }

    #[test]
    fn takes_a_port_file_nothing_listens_on_as_not_running() {
        let folder = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        assert!(!is_running(folder.path()));

        fs::write(
            folder.path().join(PORT_FILE),
            format!("{port}\n/devtools/browser/a\n"),
        )
        .unwrap();
        assert!(is_running(folder.path()));

        drop(listener);
        assert!(!is_running(folder.path()));
    }

    #[test]
    fn says_the_browser_is_missing_when_no_install_folder_has_it() {
        let folder = tempfile::tempdir().unwrap();
        let folders = InstallFolders {
            program_files: Some(folder.path().to_owned()),
            program_files_x86: None,
            local_app_data: None,
        };

        assert_eq!(
            launch(
                Browser::Chrome,
                &folder.path().join("profile"),
                None,
                &folders
            )
            .unwrap_err(),
            "browser-not-found"
        );
    }

    #[test]
    fn relays_messages_both_ways_and_closes_when_dropped() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let echo = thread::spawn(move || {
            let mut socket = tungstenite::accept(listener.accept().unwrap().0).unwrap();

            while let Ok(message) = socket.read() {
                if message.is_text() {
                    socket.send(message).unwrap();
                }
            }
        });
        let mut socket = connect(port, "/devtools/browser/test").unwrap();
        let (outgoing, receiver) = channel();
        let received = Mutex::new(Vec::new());
        let emit = |event: DebugEvent| {
            if let DebugEvent::Message { text } = event {
                received.lock().unwrap().push(text);
            }
        };

        outgoing.send("one".to_owned()).unwrap();
        outgoing.send("two".to_owned()).unwrap();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(outgoing);
        });
        pump(&mut socket, &receiver, &emit);
        stopper.join().unwrap();
        echo.join().unwrap();

        assert_eq!(received.into_inner().unwrap(), ["one", "two"]);
    }
}
