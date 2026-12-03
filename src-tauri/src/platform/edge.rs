//! Edge features foreign to the app. WebView2 brings Edge's accelerator keys and context menu
//! (downloads on Ctrl+J, print, save, history, view source, DevTools), which open dialogs or popup
//! windows: some cannot be closed in a panel, and any of them takes focus and closes the panel.
//! They are filtered natively, before any script runs, so the page needs no channel. The page's menu
//! also gets the app's capture items, chosen natively too.
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR, COREWEBVIEW2_KEY_EVENT_KIND,
    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP, ICoreWebView2_11,
    ICoreWebView2AcceleratorKeyPressedEventArgs, ICoreWebView2AcceleratorKeyPressedEventArgs2,
    ICoreWebView2ContextMenuItemCollection, ICoreWebView2Controller4, ICoreWebView2Environment9,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ContextMenuRequestedEventHandler,
    CustomItemSelectedEventHandler,
};
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_ADD, VK_BROWSER_BACK, VK_BROWSER_FORWARD, VK_CONTROL, VK_F5,
    VK_F12, VK_LEFT, VK_MENU, VK_NUMPAD0, VK_OEM_MINUS, VK_OEM_PLUS, VK_RIGHT, VK_SHIFT,
    VK_SUBTRACT, VK_TAB,
};
use windows::core::{HSTRING, Interface};

use super::browser::Revision;
use super::text;
use crate::error::Error;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Owner {
    /// The app's own UI: no browser accelerator applies.
    Ui,
    /// The untrusted page: reload, zoom and history still work as in a browser. Find is blocked:
    /// its bar is a separate popup window, so the panel loses focus and closes as it opens.
    Page,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Keys {
    key: VIRTUAL_KEY,
    ctrl: bool,
    shift: bool,
    alt: bool,
}

#[derive(PartialEq, Debug)]
enum Decision {
    /// Let WebView2 run its accelerator, if the key has one.
    Browser,
    /// The key still reaches the content as a plain key event, so the UI's editor sees Ctrl+J.
    Content,
    /// An app shortcut typed while the page has focus; the page never sees it.
    CycleMode { back: bool },
    /// Ctrl+1…5 typed while the page has focus: the tab at that position (0-based).
    SelectTab(u8),
}

fn decide(owner: Owner, keys: Keys) -> Decision {
    let Keys {
        key,
        ctrl,
        shift,
        alt,
    } = keys;
    if owner == Owner::Page && key == VK_TAB && ctrl && !alt {
        return Decision::CycleMode { back: shift };
    }
    if owner == Owner::Page && ctrl && !shift && !alt {
        for (index, digit) in (b'1'..=b'5').enumerate() {
            let numpad = VIRTUAL_KEY(VK_NUMPAD0.0 + 1 + index as u16);
            if key == VIRTUAL_KEY(u16::from(digit)) || key == numpad {
                return Decision::SelectTab(index as u8);
            }
        }
    }
    let digit_zero = VIRTUAL_KEY(u16::from(b'0'));
    let letter = |c: u8| key == VIRTUAL_KEY(u16::from(c));
    let allowed = match owner {
        // DevTools stay reachable while developing the UI.
        Owner::Ui => {
            cfg!(debug_assertions)
                && (key == VK_F12 || (ctrl && shift && !alt && (letter(b'I') || letter(b'C'))))
        }
        Owner::Page => {
            let combination = match (ctrl, shift, alt) {
                (false, _, false) => key == VK_F5,
                (true, _, false) => {
                    letter(b'R')
                        || [
                            VK_OEM_PLUS,
                            VK_OEM_MINUS,
                            VK_ADD,
                            VK_SUBTRACT,
                            VK_NUMPAD0,
                            digit_zero,
                        ]
                        .contains(&key)
                }
                (false, false, true) => key == VK_LEFT || key == VK_RIGHT,
                _ => false,
            };
            combination || key == VK_BROWSER_BACK || key == VK_BROWSER_FORWARD
        }
    };
    if allowed {
        Decision::Browser
    } else {
        Decision::Content
    }
}

/// Context menu items kept: editing everywhere, plus history and reload on the page (reloading the
/// UI would discard its state). Everything else (save, print, share, emoji, more tools, inspect,
/// open in a new window) is dropped, including names added later.
const PAGE_MENU: [&str; 3] = ["back", "forward", "reload"];
const EDIT_MENU: [&str; 9] = [
    "undo",
    "redo",
    "cut",
    "copy",
    "paste",
    "pasteAndMatchStyle",
    "selectAll",
    "copyLinkLocation",
    "copyImage",
];

/// Copies the browser makes itself, with no copy event: in the UI they would put note links and
/// images in clipboard history, which the UI's own copy keeps out (see `clipboard.rs`).
const BROWSER_COPY: [&str; 2] = ["copyLinkLocation", "copyImage"];

/// Indices to remove, highest first so earlier removals keep later indices valid. `None` is a
/// separator: kept only between two kept items.
fn menu_removals(owner: Owner, items: &[Option<String>]) -> Vec<usize> {
    let kept = |name: &str| {
        (EDIT_MENU.contains(&name) && !(owner == Owner::Ui && BROWSER_COPY.contains(&name)))
            || match owner {
                Owner::Page => PAGE_MENU.contains(&name),
                // DevTools stay reachable while developing the UI.
                Owner::Ui => cfg!(debug_assertions) && name == "inspectElement",
            }
    };
    let mut keep: Vec<bool> = items
        .iter()
        .map(|item| item.as_deref().is_none_or(kept))
        .collect();
    let mut previous_command = false;
    for (index, item) in items.iter().enumerate() {
        if !keep[index] {
            continue;
        }
        if item.is_some() {
            previous_command = true;
        } else {
            keep[index] = previous_command;
            previous_command = false;
        }
    }
    // A separator left last, after the final command was dropped.
    if let Some(last) = (0..items.len()).rev().find(|&index| keep[index])
        && items[last].is_none()
    {
        keep[last] = false;
    }
    (0..items.len())
        .rev()
        .filter(|&index| !keep[index])
        .collect()
}

/// The page menu's capture items, last, after a separator: the visible area, then the full page.
pub struct CaptureItems {
    /// In the interface language.
    pub labels: [&'static str; 2],
    /// The page revision the items bind to, read as the menu opens; None disables them.
    pub page: fn() -> Option<Revision>,
}

/// What `web-capture` tells the UI: the item chosen and the page revision the menu opened on.
#[derive(Clone, Copy, serde::Serialize)]
struct Chosen {
    full: bool,
    page: Revision,
}

/// Appends `capture`'s items to the filtered menu. Choosing one sends `web-capture` to the UI;
/// only a native menu item can, never the page. Every item is built before the menu changes, and a
/// failed insertion removes those already inserted, so the menu never keeps a part of them.
unsafe fn append_capture(
    environment: &ICoreWebView2Environment9,
    capture: &CaptureItems,
    items: &ICoreWebView2ContextMenuItemCollection,
    app: &AppHandle,
) -> windows::core::Result<()> {
    let mut count = 0;
    unsafe { items.Count(&mut count) }?;
    let no_icon = None::<&IStream>;
    let mut added = Vec::new();
    if count > 0 {
        added.push(unsafe {
            environment.CreateContextMenuItem(
                &HSTRING::new(),
                no_icon,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR,
            )
        }?);
    }
    let page = (capture.page)();
    for (label, full) in capture.labels.into_iter().zip([false, true]) {
        let item = unsafe {
            environment.CreateContextMenuItem(
                &HSTRING::from(label),
                no_icon,
                COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
            )
        }?;
        unsafe { item.SetIsEnabled(page.is_some()) }?;
        let app = app.clone();
        let chosen = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
            if let Some(page) = page {
                let _ = app.emit_to("main", "web-capture", Chosen { full, page });
            }
            Ok(())
        }));
        let mut token = 0;
        unsafe { item.add_CustomItemSelected(&chosen, &mut token) }?;
        added.push(item);
    }
    for (inserted, item) in added.iter().enumerate() {
        if let Err(error) = unsafe { items.InsertValueAtIndex(count + inserted as u32, item) } {
            for _ in 0..inserted {
                let _ = unsafe { items.RemoveValueAtIndex(count) };
            }
            return Err(error);
        }
    }
    Ok(())
}

fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

unsafe fn disable_browser_accelerator(
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
) -> windows::core::Result<()> {
    match args.cast::<ICoreWebView2AcceleratorKeyPressedEventArgs2>() {
        Ok(args) => unsafe { args.SetIsBrowserAcceleratorKeyEnabled(false) },
        Err(_) => unsafe { args.SetHandled(true) },
    }
}

/// Installs the filter, and `capture`'s items if any. For the page, waits for it before the first
/// navigation, so call it off the WebView2 UI thread; for the UI, which loads only trusted content,
/// it returns at once.
pub fn filter(
    window: &WebviewWindow,
    owner: Owner,
    capture: Option<CaptureItems>,
) -> Result<(), Error> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let app = window.app_handle().clone();
    let menu_app = app.clone();
    window.with_webview(move |view| unsafe {
        // The same runtime as the menu event; without it the menu would only lack capture items.
        let capture = capture.and_then(|capture| {
            match view.environment().cast::<ICoreWebView2Environment9>() {
                Ok(environment) => Some((environment, capture)),
                Err(error) => {
                    eprintln!("[edge] capture items unavailable: {error}");
                    None
                }
            }
        });
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            args.KeyEventKind(&mut kind)?;
            if kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP {
                if owner == Owner::Ui {
                    let mut key = 0;
                    args.VirtualKey(&mut key)?;
                    if VIRTUAL_KEY(key as u16) == VK_MENU {
                        return disable_browser_accelerator(&args);
                    }
                }
                return Ok(());
            }
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            let mut key = 0;
            args.VirtualKey(&mut key)?;
            let keys = Keys {
                key: VIRTUAL_KEY(key as u16),
                ctrl: down(VK_CONTROL),
                shift: down(VK_SHIFT),
                alt: down(VK_MENU),
            };
            match decide(owner, keys) {
                Decision::Browser => Ok(()),
                // Runtimes before 120 lack the per-key switch: consume the key rather than let
                // its browser action run (fail closed; the content then misses it too).
                Decision::Content => disable_browser_accelerator(&args),
                Decision::CycleMode { back } => {
                    args.SetHandled(true)?;
                    let _ = app.emit_to("main", "panel-toggle-mode", if back { -1i8 } else { 1i8 });
                    Ok(())
                }
                Decision::SelectTab(index) => {
                    args.SetHandled(true)?;
                    let _ = app.emit_to("main", "panel-select-tab", index);
                    Ok(())
                }
            }
        }));
        let menu = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let items = args.MenuItems()?;
            let mut count = 0;
            items.Count(&mut count)?;
            let mut described = Vec::new();
            for index in 0..count {
                let item = items.GetValueAtIndex(index)?;
                let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();
                item.Kind(&mut kind)?;
                described.push(if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR {
                    None
                } else {
                    let name = text(|value| item.Name(value))?;
                    Some(name)
                });
            }
            for index in menu_removals(owner, &described) {
                items.RemoveValueAtIndex(index as u32)?;
            }
            if let Some((environment, capture)) = &capture
                && let Err(error) = append_capture(environment, capture, &items, &menu_app)
            {
                eprintln!("[edge] capture items: {error}");
            }
            Ok(())
        }));
        // WebView2 owns handlers until the webview is destroyed.
        let install = || -> windows::core::Result<()> {
            let mut token = 0;
            view.controller()
                .add_AcceleratorKeyPressed(&handler, &mut token)?;
            view.controller()
                .CoreWebView2()?
                .cast::<ICoreWebView2_11>()?
                .add_ContextMenuRequested(&menu, &mut token)
        };
        let installed = install();
        if let Err(error) = &installed
            && owner == Owner::Ui
        {
            eprintln!("[edge] UI filter not installed: {error}");
        }
        let _ = sender.send(installed);
    })?;
    if owner == Owner::Ui {
        return Ok(());
    }
    super::installed(receiver, None, "key filter", "key filter not installed")
}

/// Refuses files and other data dragged in from outside. Tauri's `disable_drag_drop_handler` only
/// removes its own handler and leaves WebView2's HTML drops on. Waits for the WebView2 UI thread, so
/// call it off that thread.
pub fn block_external_drops(window: &WebviewWindow) -> Result<(), Error> {
    let (sender, receiver) = std::sync::mpsc::channel();
    window.with_webview(move |view| unsafe {
        let blocked = view
            .controller()
            .cast::<ICoreWebView2Controller4>()
            .and_then(|controller| controller.SetAllowExternalDrop(false));
        let _ = sender.send(blocked);
    })?;
    super::installed(
        receiver,
        None,
        "external drops",
        "external drops not blocked",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctrl(c: u8) -> Keys {
        Keys {
            key: VIRTUAL_KEY(u16::from(c)),
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    // Catches the unclosable Downloads dialog, and the find bar popup that closed the panel.
    #[test]
    fn downloads_history_print_and_save_never_open() {
        for owner in [Owner::Ui, Owner::Page] {
            for c in *b"JHPSOUNFG" {
                assert_eq!(
                    decide(owner, ctrl(c)),
                    Decision::Content,
                    "{owner:?} {}",
                    c as char
                );
            }
        }
    }

    #[test]
    fn the_page_keeps_reload_and_zoom_but_the_ui_does_not() {
        for c in *b"R0" {
            assert_eq!(decide(Owner::Page, ctrl(c)), Decision::Browser);
            assert_eq!(decide(Owner::Ui, ctrl(c)), Decision::Content);
        }
    }

    #[test]
    fn page_devtools_stay_closed() {
        let keys = Keys {
            shift: true,
            ..ctrl(b'I')
        };
        assert_eq!(decide(Owner::Page, keys), Decision::Content);
        let f12 = Keys {
            key: VK_F12,
            ctrl: false,
            ..ctrl(b'I')
        };
        assert_eq!(decide(Owner::Page, f12), Decision::Content);
    }

    fn menu(items: &[Option<&str>]) -> Vec<usize> {
        let items: Vec<_> = items.iter().map(|item| item.map(String::from)).collect();
        menu_removals(Owner::Page, &items)
    }

    // Catches Save as, Print and Inspect reaching the same dialogs the keys no longer open.
    #[test]
    fn the_context_menu_keeps_only_history_reload_and_editing() {
        let got = menu(&[
            Some("back"),
            Some("reload"),
            None,
            Some("saveAs"),
            Some("print"),
            None,
            Some("other"),
            None,
            Some("inspectElement"),
        ]);
        assert_eq!(got, [8, 7, 6, 5, 4, 3, 2]);
    }

    // Catches Reload in the UI menu discarding unsaved UI state.
    #[test]
    fn the_ui_menu_has_no_history_or_reload() {
        let items =
            [Some("back"), Some("reload"), None, Some("copy")].map(|item| item.map(String::from));
        assert_eq!(menu_removals(Owner::Ui, &items), [2, 1, 0]);
    }

    // Catches a note link or image reaching clipboard history through the browser's own copy.
    #[test]
    fn the_ui_menu_has_no_copy_outside_the_copy_event() {
        let items = [Some("copy"), Some("copyLinkLocation"), Some("copyImage")]
            .map(|item| item.map(String::from));
        assert_eq!(menu_removals(Owner::Ui, &items), [2, 1]);
        assert!(menu_removals(Owner::Page, &items).is_empty());
    }

    #[test]
    fn a_separator_stays_between_kept_groups() {
        assert_eq!(
            menu(&[Some("copy"), None, Some("print"), None, Some("paste")]),
            [3, 2]
        );
    }

    #[test]
    fn a_menu_never_starts_with_a_separator() {
        assert_eq!(menu(&[None, Some("print"), Some("copy")]), [1, 0]);
    }

    // Catches the mode shortcut working only while the UI, not the page, has focus.
    #[test]
    fn ctrl_tab_on_the_page_switches_mode() {
        let tab = Keys {
            key: VK_TAB,
            ..ctrl(0)
        };
        assert_eq!(
            decide(Owner::Page, tab),
            Decision::CycleMode { back: false }
        );
        let back = Keys { shift: true, ..tab };
        assert_eq!(
            decide(Owner::Page, back),
            Decision::CycleMode { back: true }
        );
        let alt_tab = Keys { alt: true, ..tab };
        assert_eq!(decide(Owner::Page, alt_tab), Decision::Content);
    }

    // Catches Ctrl+1…5 switching tabs everywhere except while a web page has focus.
    #[test]
    fn ctrl_digit_on_the_page_selects_a_tab() {
        assert_eq!(decide(Owner::Page, ctrl(b'1')), Decision::SelectTab(0));
        assert_eq!(decide(Owner::Page, ctrl(b'5')), Decision::SelectTab(4));
        let numpad = Keys {
            key: VIRTUAL_KEY(VK_NUMPAD0.0 + 2),
            ..ctrl(0)
        };
        assert_eq!(decide(Owner::Page, numpad), Decision::SelectTab(1));
        // AltGr arrives as Ctrl+Alt and types characters on many layouts.
        let alt_gr = Keys {
            alt: true,
            ..ctrl(b'2')
        };
        assert_eq!(decide(Owner::Page, alt_gr), Decision::Content);
        assert_eq!(decide(Owner::Page, ctrl(b'6')), Decision::Content);
    }
}
