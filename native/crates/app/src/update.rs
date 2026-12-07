use std::{
    path::{Path, PathBuf},
    process::Command,
};

use gpui::{App, ClickEvent, Window};
use gpui_component::{
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    notification::{Notification, NotificationType},
};
use toolbox_core::update::{RELEASE_URL_VARIABLE, install, newer_release, remove_leftovers};
use toolbox_i18n::{Param, t, t_with};

/// Off the main thread: finds a newer release, installs it in place of the running exe, then offers a restart.
/// A debug build only updates when `TOOLBOX_UPDATE_URL` points it at a test release.
pub fn check_for_update(window: &mut Window, cx: &mut App) {
    let is_test_release = std::env::var_os(RELEASE_URL_VARIABLE).is_some();
    if cfg!(debug_assertions) && !is_test_release {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let installing = cx.background_executor().spawn(install_newer(exe.clone()));
    window
        .spawn(cx, async move |cx| {
            let Some(version) = installing.await else {
                return;
            };
            cx.update(|window, cx| offer_restart(&version, exe, window, cx))
                .ok();
        })
        .detach();
}

/// The version installed, if any. A failed check or download leaves the running exe as it is, to try again next start.
async fn install_newer(exe: PathBuf) -> Option<String> {
    let installed = remove_leftovers(&exe)
        .map_err(|error| error.to_string())
        .and_then(|()| newer_release(env!("CARGO_PKG_VERSION")))
        .and_then(|release| match release {
            Some(release) => install(&release, &exe).map(|()| Some(release.version)),
            None => Ok(None),
        });
    installed.unwrap_or_else(|error| {
        eprintln!("update failed: {error}");
        None
    })
}

fn offer_restart(version: &str, exe: PathBuf, window: &mut Window, cx: &mut App) {
    let note = Notification::new()
        .with_type(NotificationType::Info)
        .title(t_with(
            "app.update.ready",
            &[("version", Param::Text(version))],
        ))
        .message(t("app.update.message"))
        .action(move |_, _, _| {
            let exe = exe.clone();
            Button::new("restart-updated")
                .primary()
                .label(t("app.update.restart"))
                .on_click(move |_: &ClickEvent, window, cx| restart(&exe, window, cx))
        });
    window.push_notification(note, cx);
}

fn restart(exe: &Path, window: &mut Window, cx: &mut App) {
    match Command::new(exe).spawn() {
        Ok(_) => cx.quit(),
        Err(_) => window.push_notification(
            Notification::new()
                .with_type(NotificationType::Error)
                .message(t("app.update.restartFailed")),
            cx,
        ),
    }
}
