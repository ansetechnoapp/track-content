//! Client principal CEF (`BrowserClient`) et cycle de vie (`Lifetime`) des pages navigateur.

use super::downloads_host::{SurfaceDownloads, SurfaceRequest, valid_url};
use super::restore_plan::{
    BrowserAdmission, RestoreProgress, assign_restore_slot, classify_browser_creation,
};
use super::surface_handlers::{Display, PageFocus, PageLoading};
use super::{
    DetachedWindowReady, PendingPageReplacement, STATE, WindowReady, activate_page,
    close_runtime, create_browser, create_browser_for_page, current_surface_policy, emit,
    emit_page_metadata, is_background_page, logical_page_id, page_session_id, parent_alive,
    post, rect, request_context_session_id, show_active, total_page_count,
};
use crate::keyboard_relay::ShellKeyboardRelay;
use crate::page_lifecycle;
use crate::protocol::{Command, DEFAULT_HOME_URL, Event, MAX_PAGES};
use cef::*;
use std::time::Instant;

wrap_client! {
    pub struct BrowserClient { select_new: bool, explicit_creation: bool, restore_index: Option<usize>, focus_address: bool, page_id: Option<i32>, detached: bool }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(Lifetime::new(self.select_new, self.explicit_creation, self.restore_index, self.focus_address, self.page_id, self.detached)) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(PageLoading::new()) }
        fn focus_handler(&self) -> Option<FocusHandler> { Some(PageFocus::new()) }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> { Some(ShellKeyboardRelay::new()) }
        fn command_handler(&self) -> Option<CommandHandler> { Some(crate::native_commands::Commands::new()) }
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> { Some(crate::native_commands::ContextCommands::new()) }
        fn request_handler(&self) -> Option<RequestHandler> {
            current_surface_policy().map(|_| SurfaceRequest::new())
        }
        fn download_handler(&self) -> Option<DownloadHandler> {
            current_surface_policy().map(|_| SurfaceDownloads::new())
        }
    }
}

wrap_life_span_handler! {
    struct Lifetime { select_new: bool, explicit_creation: bool, restore_index: Option<usize>, focus_address: bool, page_id: Option<i32>, detached: bool }
    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: i32,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: i32,
            _popup_features: Option<&PopupFeatures>,
            window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            if current_surface_policy().is_some() {
                if let Some(target) = target_url {
                    emit(Event::PopupBlocked {
                        target: target.to_string(),
                    });
                }
                return 1;
            }
            if !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES)
                || STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.restore_target.is_some()))
                || target_url.is_some_and(|target| {
                    let target = target.to_string();
                    !target.is_empty() && !valid_url(&target)
                })
            {
                return 1;
            }
            if let Some(client) = client {
                // A popup is a new top-level page, not the restore slot of its opener.
                // Celle d’une page d’arrière-plan reste elle aussi en arrière-plan.
                let select_new = !browser.is_some_and(|browser| {
                    is_background_page(logical_page_id(browser.identifier()))
                });
                *client = Some(BrowserClient::new(select_new, true, None, false, None, false));
            }
            // Preserve real popup/opener semantics, but create its page inside the same viewport.
            if let (Some(info), Some(config)) = (window_info, STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()))) {
                let native = WindowInfo { runtime_style: RuntimeStyle::CHROME, ..Default::default() };
                *info = if crate::native_chrome::enabled() {
                    crate::native_chrome::window_info(config.bounds)
                } else { native.set_as_child(sys::HWND(config.parent_window as *mut _), &rect(config.bounds)) };
            }
            0
        }
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let closing = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return true; };
                state.live_browsers.insert(browser.identifier(), browser.clone());
                state.closing
            });
            if closing {
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            if self.page_id.is_none()
                && self.restore_index.is_none()
                && !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES)
            {
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            let identifier = browser.identifier();
            let page_id = self.page_id.unwrap_or(identifier);
            let admission = if let Some(page_id) = self.page_id {
                BrowserAdmission::PageReplacement(page_id)
            } else {
                STATE.with(|state| {
                    let state = state.borrow();
                    let Some(state) = state.as_ref() else {
                        return BrowserAdmission::Reject;
                    };
                    let slot_available = self.restore_index.is_some_and(|index| {
                        state
                            .restore_slots
                            .as_ref()
                            .and_then(|slots| slots.get(index))
                            .is_some_and(Option::is_none)
                    });
                    classify_browser_creation(
                        self.explicit_creation,
                        self.restore_index,
                        state.restore_target,
                        slot_available,
                    )
                })
            };
            if admission == BrowserAdmission::IgnoreUnrequested {
                // The shell owns tab restoration. Do not expose Chromium's
                // independent profile restore as an extra browser tab.
                let within_budget = STATE.with(|state| {
                    state.borrow_mut().as_mut().is_some_and(|state| {
                        state.unexpected_creations.accept(Instant::now())
                    })
                });
                if within_budget {
                    if let Some(host) = browser.host() { host.close_browser(1); }
                } else {
                    emit(Event::Error { message: "Créations Chromium non sollicitées répétées : le composant a été arrêté pour empêcher une multiplication de fenêtres.".into() });
                    close_runtime(true);
                }
                return;
            }
            let mut request_context = browser.host().and_then(|host| host.request_context());
            let session_id = request_context
                .as_mut()
                .and_then(request_context_session_id);
            let Some(session_id) = session_id else {
                if let Some(replace_id) = self.page_id {
                    let restored = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let state = state.as_mut()?;
                        page_lifecycle::fail_wake(
                            &mut state.waking_pages,
                            &mut state.discarded_pages,
                            replace_id,
                        )
                    });
                    if let Some(restored) = restored {
                        emit(Event::PageDiscarded {
                            page_id: replace_id,
                            session_id: restored.session_id,
                            url: restored.url,
                            title: restored.title,
                        });
                    }
                }
                emit(Event::Error { message: "La page Chromium a un contexte de session inconnu; aucune session par défaut ne sera supposée.".into() });
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            };
            let (selected, restore_complete, bounds, visible, accepted, reject_silently, restore_order, promote_detach, failed_restore) = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                let mut restore_complete = false;
                let mut accepted = true;
                let mut reject_silently = false;
                let mut promote_detach = false;
                match (admission, s.restore_target) {
                    (BrowserAdmission::RestoreSlot(index), Some(_)) => {
                        match assign_restore_slot(
                            &mut s.restore_target,
                            &mut s.restore_slots,
                            &mut s.page_order,
                            &mut s.active_page_id,
                            index,
                            identifier,
                        ) {
                            Some(RestoreProgress::Pending) => {}
                            Some(RestoreProgress::Complete) => restore_complete = true,
                            None => accepted = false,
                        }
                    }
                    (BrowserAdmission::NewPage, None) => {
                        s.page_order.push(page_id);
                        if self.select_new || s.active_page_id.is_none() {
                            s.active_page_id = Some(page_id);
                        } else {
                            s.background_pages.insert(page_id);
                        }
                    }
                    (BrowserAdmission::PageReplacement(replacement_id), _)
                        if replacement_id == page_id
                            && s.page_order.contains(&replacement_id)
                            && s.page_sessions.get(&replacement_id) == Some(&session_id) =>
                    {
                        s.discarded_pages.remove(&replacement_id);
                        let wake_intent = page_lifecycle::complete_wake(&mut s.waking_pages, replacement_id);
                        promote_detach = wake_intent.is_some_and(|w| w.detached && !self.detached);
                    }
                    (BrowserAdmission::IgnoreUnrequested | BrowserAdmission::RejectDuringRestore, _) => {
                        accepted = false;
                        reject_silently = true;
                    }
                    _ => accepted = false,
                }
                let failed_restore = if !accepted && self.page_id.is_some() {
                    page_lifecycle::fail_wake(&mut s.waking_pages, &mut s.discarded_pages, page_id)
                } else {
                    None
                };
                if accepted {
                    s.browsers.push(browser.clone());
                    s.browser_page_ids.insert(identifier, page_id);
                    s.page_browsers.insert(page_id, identifier);
                    s.page_sessions.insert(page_id, session_id.clone());
                    s.page_created_at.insert(page_id, Instant::now());
                    s.page_metadata
                        .entry(page_id)
                        .or_insert_with(|| (String::new(), String::new()));
                    if self.detached {
                        s.detached_pages.insert(page_id);
                    } else {
                        s.detached_pages.remove(&page_id);
                    }
                }
                let restore_order = if restore_complete {
                    s.page_order.iter().filter_map(|id| s.page_sessions.get(id).map(|session_id| (*id, session_id.clone()))).collect()
                } else { Vec::new() };
                (s.active_page_id, restore_complete, s.config.bounds, s.visible, accepted, reject_silently, restore_order, promote_detach, failed_restore)
            });
            if !accepted {
                if let Some(restored) = failed_restore {
                    emit(Event::PageDiscarded {
                        page_id,
                        session_id: restored.session_id,
                        url: restored.url,
                        title: restored.title,
                    });
                }
                if !reject_silently {
                    emit(Event::Error { message: "Index de restauration CEF dupliqué ou inattendu; cette page est refusée.".into() });
                }
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            if promote_detach {
                post(Command::DetachPage { page_id });
                return;
            }
            if self.detached {
                let _ = post_task(
                    ThreadId::UI,
                    Some(&mut DetachedWindowReady::new(page_id, session_id.clone())),
                );
            } else {
                let _ = post_task(
                    ThreadId::UI,
                    Some(&mut WindowReady::new(page_id, self.focus_address)),
                );
                if self.page_id.is_some() {
                    emit(Event::PageDetached {
                        page_id,
                        session_id: session_id.clone(),
                        detached: false,
                    });
                }
            }
            if let Some(selected) = selected {
                if selected != page_id || restore_complete {
                    show_active(bounds, visible);
                    if !self.detached {
                        let _ = post_task(
                            ThreadId::UI,
                            Some(&mut WindowReady::new(selected, false)),
                        );
                    }
                }
                if let Some(session_id) = page_session_id(selected) {
                    emit(Event::Activated { page_id: selected, session_id });
                }
            }
            if restore_complete {
                STATE.with(|state| {
                    if let Some(state) = state.borrow_mut().as_mut() {
                        state.restore_slots = None;
                    }
                });
                emit(Event::RestoreComplete { page_order: restore_order, active_page_id: selected });
            }
        }
        fn on_before_close(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let identifier = browser.identifier();
            let page_id = logical_page_id(identifier);
            crate::page_targets::remove(identifier);
            let runtime_closed = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return false; };
                state.live_browsers.remove(&identifier);
                if !parent_alive(&state.config) { state.closing = true; }
                state.closing && state.live_browsers.is_empty()
            });
            let Some(closed_session) = page_session_id(page_id) else {
                // A rejected/unknown browser must not perturb the accepted page set.
                if runtime_closed { emit(Event::Closed); quit_message_loop(); }
                return;
            };
            let frame_url = browser
                .main_frame()
                .map(|frame| CefString::from(&frame.url()).to_string())
                .unwrap_or_default();
            let (
                next,
                bounds,
                visible,
                closing,
                discarded,
                replacement,
                activate_after_discard,
                wake_active,
                need_home,
            ) = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                if !parent_alive(&s.config) { s.closing = true; }
                s.browsers.retain(|b| b.identifier() != identifier);
                s.browser_page_ids.remove(&identifier);
                s.page_browsers.remove(&page_id);
                s.first_load_completed.remove(&page_id);
                s.page_created_at.remove(&page_id);
                let was_discarded = s.discarding_pages.remove(&page_id);
                let activate_after_discard = s.pending_activation_pages.remove(&page_id);
                let explicit_close = s.closing_pages.remove(&page_id);
                let pending_replacement = s.pending_replacements.remove(&page_id);
                let mut replacement = if explicit_close {
                    None
                } else {
                    pending_replacement
                };
                let was_detached = s.detached_pages.remove(&page_id);
                if (was_discarded || was_detached || replacement.is_some())
                    && s.last_created_active == Some(page_id)
                {
                    s.last_created_active = None;
                }
                if replacement.is_none() && was_detached && !explicit_close && !s.closing {
                    let (_, cached_url) = s
                        .page_metadata
                        .get(&page_id)
                        .cloned()
                        .unwrap_or_default();
                    let url = page_lifecycle::merge_non_empty_url(&cached_url, &frame_url);
                    if valid_url(&url) {
                        replacement = Some(PendingPageReplacement {
                            session_id: closed_session.clone(),
                            url,
                            detached: false,
                        });
                    }
                }
                let discard_completed =
                    was_discarded && !explicit_close && replacement.is_none();
                let preserve_slot = discard_completed || replacement.is_some();
                if was_discarded
                    && let Some(discarded) = s.discarded_pages.get_mut(&page_id)
                    && !frame_url.is_empty()
                    && frame_url != "about:blank"
                {
                    discarded.url = frame_url.clone();
                }
                if !preserve_slot {
                    let old_index = s.page_order.iter().position(|id| *id == page_id).unwrap_or(0);
                    let next_in_session = page_lifecycle::next_page_in_session_on_close(
                        &s.page_order,
                        &s.page_sessions,
                        page_id,
                    );
                    s.page_order.retain(|id| *id != page_id);
                    s.page_sessions.remove(&page_id);
                    s.page_metadata.remove(&page_id);
                    s.favicons.closed(page_id);
                    s.discarded_pages.remove(&page_id);
                    s.waking_pages.remove(&page_id);
                    s.background_pages.remove(&page_id);
                    if s.active_page_id == Some(page_id) {
                        s.active_page_id = next_in_session.or_else(|| {
                            if old_index > 0 {
                                s.page_order.get(old_index - 1).copied()
                            } else {
                                s.page_order.first().copied()
                            }
                        });
                    }
                }
                let wake_active = s.active_page_id.filter(|id| {
                    s.discarded_pages.contains_key(id) && !s.waking_pages.contains_key(id)
                });
                let next = s.active_page_id.and_then(|id| {
                    let browser_id = s.page_browsers.get(&id).copied()?;
                    s.browsers.iter().find(|b| b.identifier() == browser_id).cloned()
                });
                let need_home = replacement.is_none()
                    && s.page_order.is_empty()
                    && s.waking_pages.is_empty();
                (
                    next,
                    s.config.bounds,
                    s.visible,
                    s.closing,
                    discard_completed.then(|| s.discarded_pages.get(&page_id).cloned()).flatten(),
                    replacement,
                    activate_after_discard,
                    wake_active,
                    need_home,
                )
            });
            let has_replacement = replacement.is_some();
            if let Some(discarded) = discarded {
                emit(Event::PageDiscarded {
                    page_id,
                    session_id: discarded.session_id,
                    url: discarded.url,
                    title: discarded.title,
                });
                if activate_after_discard && !closing {
                    activate_page(page_id);
                }
            } else if let Some(replacement) = replacement {
                if !closing
                    && !create_browser_for_page(
                        &replacement.url,
                        &replacement.session_id,
                        page_id,
                        replacement.detached,
                    )
                {
                    emit(Event::Error {
                        message: "Impossible de recréer l’onglet Chromium après son remplacement.".into(),
                    });
                }
            } else {
                emit(Event::PageClosed { page_id, session_id: closed_session.clone() });
            }
            if closing {
                if runtime_closed { emit(Event::Closed); quit_message_loop(); }
            } else if let Some(next) = next {
                show_active(bounds, visible);
                let next_page_id = logical_page_id(next.identifier());
                if !STATE.with(|state| {
                    state
                        .borrow()
                        .as_ref()
                        .is_some_and(|state| state.detached_pages.contains(&next_page_id))
                }) {
                    let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(next_page_id, false)));
                }
                if let Some(session_id) = page_session_id(next_page_id) {
                    emit(Event::Activated { page_id: next_page_id, session_id });
                }
                emit_page_metadata(&next, None);
            } else if let Some(wake_id) = wake_active {
                activate_page(wake_id);
            } else if has_replacement || !need_home {
                // Keep the surviving sleeping, waking, or replacement tab slot without opening a stray home page.
            } else if !create_browser(DEFAULT_HOME_URL, &closed_session, None) {
                emit(Event::Error { message: "Impossible de conserver une page d’accueil active.".into() });
                close_runtime(true);
            }
        }
    }
}

