//! The menu bar (tray) icon. GPUI has none, so the tray-icon crate draws it; its menu events are polled on the main
//! thread and turned into the same actions the window's menus and shortcuts use.
use std::time::Duration;

use gpui::{App, Global, WeakEntity};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::Gallery;

struct Tray(#[allow(dead_code)] TrayIcon);
impl Global for Tray {}

/// A 22px template-style mark: an orange square, the Burrow plate at menu-bar size.
fn mark() -> Icon {
    let n = 44u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    for y in 8..36 {
        for x in 8..36 {
            let i = ((y * n + x) * 4) as usize;
            let edge = x < 10 || x > 33 || y < 10 || y > 33;
            let cut = x + (36 - y) > 60; // the cut top-right corner
            if cut {
                continue;
            }
            let (r, g, b) = if edge {
                (0x0d, 0x0d, 0x0f)
            } else {
                (0xf1, 0x62, 0x22)
            };
            rgba[i..i + 4].copy_from_slice(&[r, g, b, 0xff]);
        }
    }
    Icon::from_rgba(rgba, n, n).expect("tray icon")
}

pub fn install(gallery: WeakEntity<Gallery>, cx: &mut App) {
    let toggle = MenuItem::new("Start / Stop", true, None);
    let debug = MenuItem::new("Debug Window", true, None);
    let found = MenuItem::new("Simulate a New Computer", true, None);
    let quit = MenuItem::new("Quit Burrow", true, None);
    let menu = Menu::new();
    let _ = menu.append_items(&[
        &toggle,
        &debug,
        &found,
        &PredefinedMenuItem::separator(),
        &quit,
    ]);
    let Ok(tray) = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Burrow")
        .with_icon(mark())
        .build()
    else {
        return;
    };
    cx.set_global(Tray(tray));
    let ids = (
        toggle.id().clone(),
        debug.id().clone(),
        found.id().clone(),
        quit.id().clone(),
    );
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                let id = ev.id;
                let gallery = gallery.clone();
                let ids = ids.clone();
                let _ = cx.update(move |cx| {
                    if id == ids.3 {
                        cx.quit();
                        return;
                    }
                    let Some(window) = cx
                        .windows()
                        .into_iter()
                        .find(|w| w.downcast::<Gallery>().is_some())
                    else {
                        return;
                    };
                    let _ = window.update(cx, |_, window, cx| {
                        if id == ids.0 {
                            window.dispatch_action(Box::new(crate::ToggleRunning), cx);
                        } else if id == ids.1 {
                            window.dispatch_action(Box::new(crate::OpenDebug), cx);
                        } else if id == ids.2 {
                            window.dispatch_action(Box::new(crate::SimulateFound), cx);
                        }
                    });
                    let _ = gallery;
                });
            }
        }
    })
    .detach();
}
