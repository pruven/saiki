use crate::{controls::Controls, show_demo};
use anyhow::Result;
use gpui::{App, KeyBinding, Menu, MenuItem, QuitMode, actions};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSRunningApplication, NSWindow};
use objc2_foundation::ns_string;
use std::cell::Cell;

actions!(saiki, [OpenControls, StartCapture, PauseCapture, QuitSaiki]);

pub fn start(cx: &mut App, demo: bool, available: bool) -> Result<()> {
    let main_thread = MainThreadMarker::new().expect("Saiki runs AppKit on the main thread");
    NSWindow::setAllowsAutomaticWindowTabbing(false, main_thread);
    cx.on_action(|_: &QuitSaiki, cx| cx.quit());
    cx.bind_keys([KeyBinding::new("cmd-q", QuitSaiki, None)]);
    let mut items = Vec::new();

    if !demo {
        cx.set_quit_mode(QuitMode::Explicit);
        let (status, _) = async_channel::bounded(1);
        let state = Controls::new(cx, available, status);
        let window = Cell::new(Controls::show(cx, &state)?);
        let controls = state.clone();
        cx.on_action(move |_: &OpenControls, cx| {
            cx.activate(true);
            if window
                .get()
                .update(cx, |_, window, _| window.activate_window())
                .is_err()
            {
                match Controls::show(cx, &controls) {
                    Ok(handle) => window.set(handle),
                    Err(error) => eprintln!("saiki: open controls: {error}"),
                }
            }
        });
        let controls = state.clone();
        cx.on_action(move |_: &StartCapture, cx| controls.update(cx, |this, cx| this.start(cx)));
        cx.on_action(move |_: &PauseCapture, cx| state.update(cx, |this, cx| this.stop(cx)));
        items.extend([
            MenuItem::action("Open Saiki", OpenControls),
            MenuItem::action("Start capture", StartCapture),
            MenuItem::action("Pause capture", PauseCapture),
            MenuItem::separator(),
        ]);
    }

    items.push(MenuItem::action("Quit Saiki", QuitSaiki));
    cx.set_menus([Menu::new("Saiki").items(items)]);
    if demo {
        show_demo(cx)?;
    }
    Ok(())
}

pub fn reopen(cx: &mut App) {
    cx.dispatch_action(&OpenControls);
}

pub fn quit_running_app() -> Result<()> {
    let current = NSRunningApplication::currentApplication();
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(ns_string!(
        "io.github.pruven.saiki"
    ));
    if let Some(app) = apps.iter().find(|app| *app != current) {
        anyhow::ensure!(app.terminate(), "could not quit the running Saiki app");
    }
    Ok(())
}
