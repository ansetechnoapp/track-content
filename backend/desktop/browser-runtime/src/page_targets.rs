//! Bind each admitted CEF browser to its exact DevTools target, without reading
//! page content or exposing a remote debugging endpoint in manual mode.
use cef::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Duration, Instant},
};

struct Entry {
    _registration: Registration,
    requested: Instant,
    ready: bool,
}
thread_local! { static TARGETS: RefCell<HashMap<i32, Entry>> = RefCell::new(HashMap::new()); }

pub fn ensure(browser: &Browser) {
    let id = browser.identifier();
    let Some(host) = browser.host() else {
        return;
    };
    let send = TARGETS.with(|targets| {
        let mut targets = targets.borrow_mut();
        if let Some(entry) = targets.get_mut(&id) {
            if entry.ready || entry.requested.elapsed() < Duration::from_secs(1) {
                return false;
            }
            entry.requested = Instant::now();
        } else {
            let Some(registration) =
                host.add_dev_tools_message_observer(Some(&mut TargetObserver::new()))
            else {
                return false;
            };
            targets.insert(
                id,
                Entry {
                    _registration: registration,
                    requested: Instant::now(),
                    ready: false,
                },
            );
        }
        true
    });
    if send {
        host.send_dev_tools_message(Some(br#"{"id":1,"method":"Target.getTargetInfo"}"#));
    }
}

pub fn remove(id: i32) {
    TARGETS.with(|targets| {
        targets.borrow_mut().remove(&id);
    });
}
pub fn clear() {
    TARGETS.with(|targets| targets.borrow_mut().clear());
}

wrap_dev_tools_message_observer! {
    struct TargetObserver;
    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(&self, browser: Option<&mut Browser>, message_id: i32, success: i32, result: Option<&[u8]>) {
            if message_id != 1 || success == 0 { return; }
            let (Some(browser), Some(bytes)) = (browser, result) else { return; };
            let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else { return; };
            let Some(target) = value["targetInfo"]["targetId"].as_str().filter(|id| !id.is_empty() && id.len() <= 128) else { return; };
            let id = browser.identifier();
            TARGETS.with(|targets| { if let Some(entry) = targets.borrow_mut().get_mut(&id) { entry.ready = true; } });
            crate::host::page_target(id, target.to_owned());
        }
    }
}
