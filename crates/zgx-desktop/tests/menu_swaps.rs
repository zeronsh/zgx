//! The menu bar made again and again, as an app's menus changing makes it
//! (a plugin loading, reloading or going), with a shortcut pressed after
//! each: every press reaches a live item, never one of a bar AppKit let go.
//! On the main thread (`fn main`), where AppKit's menus are made.
fn main() {
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use zgx::input::Key;
        use zgx_desktop::app_menu::{AppMenu, AppMenuEntry, MenuAccelerator, StandardItem, debug_menu_swaps};
        static CHOSEN: AtomicUsize = AtomicUsize::new(0);
        muda::MenuEvent::set_event_handler(Some(|_: muda::MenuEvent| {
            CHOSEN.fetch_add(1, Ordering::SeqCst);
        }));
        let mtm = objc2::MainThreadMarker::new().unwrap();
        let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        app.finishLaunching();
        let export = || {
            AppMenuEntry::item("Export", "export").accelerator(MenuAccelerator::primary(Key::Character("e".into())))
        };
        let bar = |plugins: usize| {
            let mut menus = vec![
                AppMenu::new(zgx_desktop::APPLICATION_MENU, [AppMenuEntry::item("Settings…", "settings")]),
                AppMenu::new("File", [export()]),
                AppMenu::new("Edit", [AppMenuEntry::Standard(StandardItem::Copy), AppMenuEntry::Standard(StandardItem::Paste)]),
                AppMenu::new("View", [AppMenuEntry::item("Sidebar", "sidebar")]),
            ];
            if plugins > 0 {
                menus.push(AppMenu::new(
                    "Plugins",
                    (0..plugins).map(|n| AppMenuEntry::item(format!("Plugin {n}"), format!("plugin.{n}"))),
                ));
            }
            menus.push(AppMenu::new("Window", []));
            menus.push(AppMenu::new("Help", [AppMenuEntry::item("Guide", "guide")]));
            menus
        };
        let bars = [bar(0), bar(1), bar(3), bar(1)];
        let rounds = std::env::var("MENU_SWAP_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(400);
        for through_app in [false, true] {
            let before = CHOSEN.load(Ordering::SeqCst);
            let taken = debug_menu_swaps(&bars, rounds, "e", through_app).unwrap();
            let chosen = CHOSEN.load(Ordering::SeqCst) - before;
            println!("menu_swaps: {rounds} bars made, ⌘E pressed after each (through the app: {through_app}): {taken} taken, {chosen} chosen");
            assert_eq!(chosen, rounds, "a press after a new bar didn't run its item");
        }
        println!("menu_swaps: every press after a new bar reached its item");
    }
}
