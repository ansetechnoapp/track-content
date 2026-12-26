//! Route Chrome's window/tab commands through the same pages as the native rail.
use cef::*;
use std::{ffi::CStr, sync::OnceLock};

/// Page vierge commune à Ctrl+T et au bouton « + » : l’adresse prend le focus.
pub(crate) const NEW_PAGE_URL: &str = "about:blank";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    Next,
    Previous,
    Index(usize),
    Last,
}

pub(crate) fn selected_page(
    order: &[i32],
    active: Option<i32>,
    selection: Selection,
) -> Option<i32> {
    if order.is_empty() {
        return None;
    }
    let current = active
        .and_then(|id| order.iter().position(|candidate| *candidate == id))
        .unwrap_or(0);
    let index = match selection {
        Selection::Next => (current + 1) % order.len(),
        Selection::Previous => (current + order.len() - 1) % order.len(),
        Selection::Index(index) => index,
        Selection::Last => order.len() - 1,
    };
    order.get(index).copied()
}

#[derive(Clone, Copy)]
enum Action {
    NewPage,
    CloseTab,
    Open(&'static str),
    Select(Selection),
    Unavailable(&'static str),
}

fn action(command_id: i32) -> Option<Action> {
    static COMMANDS: OnceLock<Vec<(i32, Action)>> = OnceLock::new();
    COMMANDS.get_or_init(|| {
        let names: &[(&CStr, Action)] = &[
            (c"IDC_NEW_TAB", Action::NewPage),
            (c"IDC_NEW_TAB_TO_RIGHT", Action::NewPage),
            (c"IDC_NEW_WINDOW", Action::NewPage),
            (c"IDC_CLOSE_TAB", Action::CloseTab),
            (c"IDC_SHOW_BOOKMARK_MANAGER", Action::Open("chrome://bookmarks/")),
            (c"IDC_BOOKMARK_MANAGER", Action::Open("chrome://bookmarks/")),
            (c"IDC_MANAGE_EXTENSIONS", Action::Open("chrome://extensions/")),
            (c"IDC_SELECT_NEXT_TAB", Action::Select(Selection::Next)),
            (c"IDC_SELECT_PREVIOUS_TAB", Action::Select(Selection::Previous)),
            (c"IDC_SELECT_TAB_0", Action::Select(Selection::Index(0))),
            (c"IDC_SELECT_TAB_1", Action::Select(Selection::Index(1))),
            (c"IDC_SELECT_TAB_2", Action::Select(Selection::Index(2))),
            (c"IDC_SELECT_TAB_3", Action::Select(Selection::Index(3))),
            (c"IDC_SELECT_TAB_4", Action::Select(Selection::Index(4))),
            (c"IDC_SELECT_TAB_5", Action::Select(Selection::Index(5))),
            (c"IDC_SELECT_TAB_6", Action::Select(Selection::Index(6))),
            (c"IDC_SELECT_TAB_7", Action::Select(Selection::Index(7))),
            (c"IDC_SELECT_LAST_TAB", Action::Select(Selection::Last)),
            (c"IDC_NEW_INCOGNITO_WINDOW", Action::Unavailable("La navigation privée n’est pas disponible dans les espaces de travail persistants.")),
            (c"IDC_BOOKMARK_BAR_OPEN_ALL_INCOGNITO", Action::Unavailable("La navigation privée n’est pas disponible dans les espaces de travail persistants.")),
            (c"IDC_BOOKMARK_BAR_OPEN_INCOGNITO", Action::Unavailable("La navigation privée n’est pas disponible dans les espaces de travail persistants.")),
            (c"IDC_FULLSCREEN", Action::Unavailable("Le navigateur reste dans le cadre de Track Content. Agrandis la fenêtre du logiciel pour disposer de plus d’espace.")),
            (c"IDC_EXIT", Action::Unavailable("Ferme Track Content depuis la fenêtre du logiciel.")),
            (c"IDC_CLOSE_WINDOW", Action::Unavailable("Ferme les pages depuis le navigateur intégré ou la fenêtre depuis Track Content.")),
            (c"IDC_MOVE_TAB_TO_NEW_WINDOW", Action::Unavailable("Les pages restent dans le navigateur intégré de Track Content.")),
        ];
        names.iter().filter_map(|(name, action)| {
            // Resolve against the installed CEF version; never hard-code IDs.
            let id = unsafe { sys::cef_id_for_command_id_name(name.as_ptr()) };
            (id >= 0).then_some((id, *action))
        }).collect()
    }).iter().find_map(|(id, action)| (*id == command_id).then_some(*action))
}

fn is_command(command_id: i32, name: &CStr) -> bool {
    let resolved = unsafe { sys::cef_id_for_command_id_name(name.as_ptr()) };
    resolved >= 0 && resolved == command_id
}

wrap_context_menu_handler! {
    pub struct ContextCommands;
    impl ContextMenuHandler {
        fn on_before_context_menu(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _params: Option<&mut ContextMenuParams>, model: Option<&mut MenuModel>) {
            if let Some(model) = model {
                let private = unsafe { sys::cef_id_for_command_id_name(c"IDC_CONTENT_CONTEXT_OPENLINKOFFTHERECORD".as_ptr()) };
                if private >= 0 { model.set_enabled(private, 0); }
            }
        }
        fn on_context_menu_command(&self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>, params: Option<&mut ContextMenuParams>, command_id: i32, _flags: EventFlags) -> i32 {
            if is_command(command_id, c"IDC_CONTENT_CONTEXT_OPENLINKOFFTHERECORD") {
                crate::host::command_error("La navigation privée n’est pas disponible dans les espaces de travail persistants.");
                return 1;
            }
            let link = is_command(command_id, c"IDC_CONTENT_CONTEXT_OPENLINKNEWTAB")
                || is_command(command_id, c"IDC_CONTENT_CONTEXT_OPENLINKNEWWINDOW");
            let media = is_command(command_id, c"IDC_CONTENT_CONTEXT_OPENIMAGENEWTAB")
                || is_command(command_id, c"IDC_CONTENT_CONTEXT_OPEN_ORIGINAL_IMAGE_NEW_TAB")
                || is_command(command_id, c"IDC_CONTENT_CONTEXT_OPENAVNEWTAB");
            if !link && !media { return 0; }
            if crate::host::refuse_when_capture_locked() { return 1; }
            if let Some(params) = params {
                let url = if link { params.link_url() } else { params.source_url() };
                crate::host::open_chrome_page(browser.map(|browser| browser.identifier()), &CefString::from(&url).to_string(), false);
            }
            1
        }
    }
}

wrap_command_handler! {
    pub struct Commands;
    impl CommandHandler {
        fn on_chrome_command(&self, browser: Option<&mut Browser>, command_id: i32, _disposition: WindowOpenDisposition) -> i32 {
            let Some(action) = action(command_id) else { return 0; };
            let page = browser.as_ref().map(|browser| browser.identifier());
            if matches!(action, Action::CloseTab) && page.is_some_and(crate::host::is_detached) {
                // Fermer une fenêtre détachée ramène sa page dans le Navigateur.
                return 0;
            }
            if !matches!(action, Action::Unavailable(_)) && crate::host::refuse_when_capture_locked() {
                return 1;
            }
            match action {
                Action::NewPage => crate::host::open_chrome_page(page, NEW_PAGE_URL, true),
                Action::CloseTab => crate::host::close_chrome_page(page),
                Action::Open(url) => crate::host::open_chrome_page(page, url, false),
                Action::Select(selection) => crate::host::select_chrome_page(selection),
                Action::Unavailable(message) => crate::host::command_error(message),
            }
            1
        }
        fn is_chrome_app_menu_item_visible(&self, _browser: Option<&mut Browser>, _command_id: i32) -> i32 { 1 }
        fn is_chrome_app_menu_item_enabled(&self, _browser: Option<&mut Browser>, command_id: i32) -> i32 {
            i32::from(!matches!(action(command_id), Some(Action::Unavailable(_))))
        }
        // The Rust wrapper's default integer is zero. Preserve the CEF SDK's
        // true defaults so installing a handler does not hide native controls.
        fn is_chrome_page_action_icon_visible(&self, _kind: ChromePageActionIconType) -> i32 { 1 }
        fn is_chrome_toolbar_button_visible(&self, _kind: ChromeToolbarButtonType) -> i32 { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::{Selection, selected_page};

    #[test]
    fn shell_order_controls_shortcuts_even_when_chrome_windows_differ() {
        let order = [61, 17, 93];
        assert_eq!(selected_page(&order, Some(93), Selection::Next), Some(61));
        assert_eq!(
            selected_page(&order, Some(61), Selection::Previous),
            Some(93)
        );
        assert_eq!(
            selected_page(&order, Some(17), Selection::Index(0)),
            Some(61)
        );
        assert_eq!(selected_page(&order, Some(17), Selection::Last), Some(93));
        assert_eq!(selected_page(&order, Some(17), Selection::Index(7)), None);
        assert_eq!(selected_page(&[], None, Selection::Next), None);
    }
}
