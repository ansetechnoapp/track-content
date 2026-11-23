//! Isolated CEF child for local application pages; never borrows a user browser session.
use super::embed::{self, Component};
use eframe::egui;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions, TryLockError};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use std::thread;
use std::time::{Duration, Instant};

const PROFILE_LOCK_WAIT: Duration = Duration::from_secs(5);
const PROFILE_LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(100);

fn acquire_profile_lock(
    lock: &std::fs::File,
    cancel: &AtomicBool,
) -> Result<(), String> {
    acquire_profile_lock_with_timeout(lock, cancel, PROFILE_LOCK_WAIT)
}

fn acquire_profile_lock_with_timeout(
    lock: &std::fs::File,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("Démarrage CEF local annulé.".to_owned());
        }
        if Instant::now() >= deadline {
            return Err(profile_lock_timeout_message(timeout));
        }
        match lock.try_lock() {
            Ok(()) if Instant::now() < deadline => return Ok(()),
            Ok(()) => {
                let _ = lock.unlock();
                return Err(profile_lock_timeout_message(timeout));
            }
            Err(TryLockError::WouldBlock) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(profile_lock_timeout_message(timeout));
                }
                thread::sleep(PROFILE_LOCK_RETRY_INTERVAL.min(remaining));
            }
            Err(TryLockError::Error(error)) => return Err(error.to_string()),
        }
    }
}

fn profile_lock_timeout_message(timeout: Duration) -> String {
    let duration = if timeout.as_secs() > 0 {
        format!("{} s", timeout.as_secs())
    } else {
        format!("{} ms", timeout.as_millis())
    };
    format!(
        "Le profil CEF reste verrouillé après {duration}. Ferme l’autre fenêtre Track Content ou attends sa fermeture, puis réessaie."
    )
}

pub(crate) struct CefLocalSurface {
    profile: Option<PathBuf>,
    policy: Option<embed::protocol::SurfacePolicy>,
    offscreen_renderer_enabled: bool,
    component: Option<Component>,
    start_receiver: Option<Receiver<Result<Component, String>>>,
    start_cancel: Option<Arc<AtomicBool>>,
    exit_receiver: Option<Receiver<String>>,
    events: VecDeque<embed::protocol::Event>,
    error: Option<String>,
    restart_blocked: bool,
    closing: bool,
    pending_open: Option<PendingOpen>,
}

struct PendingOpen {
    parent: u64,
    bounds: embed::protocol::Bounds,
    profile: PathBuf,
    url: String,
    policy: embed::protocol::SurfacePolicy,
    offscreen_renderer_enabled: bool,
}

impl Default for CefLocalSurface {
    fn default() -> Self {
        Self {
            profile: None,
            policy: None,
            offscreen_renderer_enabled: false,
            component: None,
            start_receiver: None,
            start_cancel: None,
            exit_receiver: None,
            events: VecDeque::new(),
            error: None,
            restart_blocked: false,
            closing: false,
            pending_open: None,
        }
    }
}

impl CefLocalSurface {
    pub fn open(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        rect: egui::Rect,
        pixels_per_point: f32,
        profile_name: &'static str,
        offscreen_renderer_enabled: bool,
        url: String,
        policy: embed::protocol::SurfacePolicy,
    ) -> Result<(), String> {
        // Never send the optional field to an older helper that rejects unknown config keys.
        // Verifying libcef.dll can take tens of seconds on slower disks; keep
        // that first SHA-256 pass off the UI thread so egui and agent heartbeats
        // remain responsive while the renderer waits for a verified runtime.
        if offscreen_renderer_enabled {
            let Some(runtime) = embed::verified_runtime_identity() else {
                if embed::runtime_identity_validation() == "failed" {
                    return Err(embed::runtime_identity().err().unwrap_or_else(|| {
                        "Le runtime CEF installé ne fournit pas la surface windowless requise par le rendu natif.".into()
                    }));
                }
                embed::request_runtime_validation();
                ctx.request_repaint_after(Duration::from_millis(200));
                return Ok(());
            };
            if !runtime.offscreen_renderer {
                return Err(
                    "Le runtime CEF installé ne fournit pas la surface windowless requise par le rendu natif.".into(),
                );
            }
        }
        let profile = crate::desktop_data::root()?.join(profile_name);
        let parent = super::windows::owner_window(frame)?;
        let bounds = embed::initial_bounds(parent, rect, pixels_per_point)?;
        self.poll(ctx)?;
        if self
            .profile
            .as_ref()
            .is_some_and(|current| current != &profile)
            || self
                .policy
                .as_ref()
                .is_some_and(|current| current != &policy)
            || (self.profile.is_some()
                && self.offscreen_renderer_enabled != offscreen_renderer_enabled)
        {
            self.pending_open = Some(PendingOpen {
                parent: parent as u64,
                bounds,
                profile,
                url,
                policy,
                offscreen_renderer_enabled,
            });
            self.close();
            return Ok(());
        }
        if self.closing {
            self.pending_open = Some(PendingOpen {
                parent: parent as u64,
                bounds,
                profile,
                url,
                policy,
                offscreen_renderer_enabled,
            });
            ctx.request_repaint_after(Duration::from_millis(100));
            return Ok(());
        }
        if self.component.is_some() || self.start_receiver.is_some() {
            return Ok(());
        }
        // An automatically prepared surface is polled every frame. A failed
        // child must remain stopped until an explicit close/retry or new context.
        if self.restart_blocked {
            return Err(self.error.clone().unwrap_or_else(|| {
                "Le navigateur CEF local est arrêté après un échec.".to_owned()
            }));
        }
        self.launch(
            ctx,
            parent as u64,
            bounds,
            profile,
            url,
            policy,
            offscreen_renderer_enabled,
        )
    }

    fn launch(
        &mut self,
        ctx: &egui::Context,
        parent: u64,
        bounds: embed::protocol::Bounds,
        profile: PathBuf,
        url: String,
        policy: embed::protocol::SurfacePolicy,
        offscreen_renderer_enabled: bool,
    ) -> Result<(), String> {
        let (started, receiver) = mpsc::sync_channel(1);
        let (exited, exit_receiver) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let worker_profile = profile.clone();
        let worker_policy = policy.clone();
        let worker_offscreen_renderer_enabled = offscreen_renderer_enabled;
        let worker_name = profile
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("application")
            .to_owned();
        let spawn = thread::Builder::new()
            .name(format!("cef-local-{worker_name}"))
            .spawn(move || {
                let result = (|| {
                    if worker_cancel.load(Ordering::Acquire) {
                        return Err("Démarrage CEF local annulé.".to_owned());
                    }
                    fs::create_dir_all(&worker_profile).map_err(|error| {
                        format!("Profil CEF local indisponible : {error}")
                    })?;
                    let lock = OpenOptions::new()
                        .read(true)
                        .write(true)
                        .create(true)
                        .truncate(false)
                        .open(worker_profile.join("surface.lock"))
                        .map_err(|error| error.to_string())?;
                    acquire_profile_lock(&lock, &worker_cancel)?;
                    if worker_cancel.load(Ordering::Acquire) {
                        drop(lock);
                        return Err("Démarrage CEF local annulé.".to_owned());
                    }
                    match fs::remove_file(worker_profile.join("DevToolsActivePort")) {
                        Ok(()) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                        Err(error) => {
                            drop(lock);
                            return Err(format!("Ancien point CDP du profil CEF local inaccessible : {error}"));
                        }
                    }
                    let (component, mut child, _executable, config_file) =
                        embed::Component::start_for_surface(
                            parent,
                            bounds,
                            worker_profile.clone(),
                            url,
                            worker_policy,
                            worker_offscreen_renderer_enabled,
                        )?;
                    let alive = Arc::clone(&component.alive);
                    let sent = started.send(Ok(component)).is_ok();
                    if !sent {
                        // Dropping the receiver also drops the component and queues Close.
                    }
                    let mut wait_error = None;
                    let exit_detail = loop {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                let code = status
                                    .code()
                                    .map(|code| code.to_string())
                                    .unwrap_or_else(|| "aucun (arrêt par signal)".to_owned());
                                break match wait_error {
                                    Some(error) => format!(
                                        "code de sortie {code}; erreur d’attente précédente: {error}"
                                    ),
                                    None => format!("code de sortie {code}"),
                                };
                            }
                            Ok(None) => thread::sleep(Duration::from_millis(120)),
                            Err(error) => {
                                wait_error.get_or_insert_with(|| error.to_string());
                                thread::sleep(Duration::from_millis(120));
                            }
                        }
                    };
                    drop(lock);
                    drop(config_file);
                    alive.store(false, Ordering::Release);
                    let _ = exited.send(exit_detail);
                    return Ok(());
                })();
                if let Err(error) = result {
                    let _ = started.send(Err(error));
                    let _ = exited.send("échec pendant le démarrage CEF".into());
                }
            });
        if let Err(error) = spawn {
            return Err(format!(
                "Impossible de démarrer la vue CEF locale : {error}"
            ));
        }
        self.profile = Some(profile);
        self.policy = Some(policy);
        self.offscreen_renderer_enabled = offscreen_renderer_enabled;
        self.start_receiver = Some(receiver);
        self.start_cancel = Some(cancel);
        self.exit_receiver = Some(exit_receiver);
        self.error = None;
        ctx.request_repaint_after(Duration::from_millis(100));
        Ok(())
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Result<(), String> {
        if let Some(receiver) = self.start_receiver.as_ref() {
            match receiver.try_recv() {
                Ok(Ok(component)) => {
                    self.start_receiver = None;
                    self.start_cancel = None;
                    if self.closing {
                        let _ = component.send(embed::protocol::Command::Close);
                    } else {
                        self.component = Some(component);
                    }
                }
                Ok(Err(error)) => {
                    self.start_receiver = None;
                    self.start_cancel = None;
                    if !self.closing {
                        self.error = Some(error.clone());
                        self.restart_blocked = true;
                        return Err(error);
                    }
                    // Cancellation during startup still owns the exit receiver.
                    // Let the common close path consume it and resume pending work.
                }
                Err(TryRecvError::Disconnected) => {
                    self.start_receiver = None;
                    self.start_cancel = None;
                    if !self.closing {
                        let error =
                            "Le démarrage CEF local s’est arrêté avant sa réponse.".to_owned();
                        self.error = Some(error.clone());
                        self.restart_blocked = true;
                        return Err(error);
                    }
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
        }

        if let Some(component) = self.component.as_mut() {
            if component.process_is_alive() {
                if let Err(error) = component.poll() {
                    self.error = Some(error.clone());
                    return Err(error);
                }
                for event in component.take_surface_events() {
                    embed::queue_surface_event(&mut self.events, event);
                }
            }
        }

        if let Some(exit_detail) = self.poll_exit() {
            let unexpected_exit = !self.closing;
            self.finish_close();
            if unexpected_exit {
                self.restart_blocked = true;
                self.pending_open = None;
                let error = self.error.get_or_insert_with(|| {
                    format!("Le processus CEF local s’est arrêté de façon inattendue ({exit_detail}). La relance automatique est suspendue.")
                }).clone();
                return Err(error);
            }
            if let Some(pending) = self.pending_open.take() {
                self.launch(
                    ctx,
                    pending.parent,
                    pending.bounds,
                    pending.profile,
                    pending.url,
                    pending.policy,
                    pending.offscreen_renderer_enabled,
                )?;
            }
        } else if self.component.is_some() || self.exit_receiver.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        Ok(())
    }

    pub fn sync(
        &mut self,
        ctx: &egui::Context,
        visible: bool,
        rect: Option<egui::Rect>,
        pixels_per_point: f32,
    ) -> Result<(), String> {
        self.poll(ctx)?;
        let Some(component) = self.component.as_mut() else {
            return Ok(());
        };
        component.sync(
            visible && !self.closing,
            rect,
            pixels_per_point,
            false,
            None,
            None,
        )
    }

    pub fn has_view(&self) -> bool {
        !self.closing && (self.component.is_some() || self.start_receiver.is_some())
    }

    pub fn url(&self) -> Option<&str> {
        let component = self.component.as_ref()?;
        let active = component.active_page_id()?;
        component
            .pages()
            .iter()
            .find(|page| page.id == active)
            .map(|page| page.url.as_str())
    }

    pub fn target_id(&self) -> Option<&str> {
        self.component.as_ref()?.active_target_id()
    }

    pub fn failure(&self) -> Option<&str> {
        self.restart_blocked
            .then(|| self.error.as_deref())
            .flatten()
    }

    pub fn can_go_back(&self) -> bool {
        self.component
            .as_ref()
            .and_then(|component| {
                component
                    .active_page_id()
                    .and_then(|id| component.navigation_state(id))
            })
            .is_some_and(|(_, can_go_back, _)| can_go_back)
    }

    pub fn can_go_forward(&self) -> bool {
        self.component
            .as_ref()
            .and_then(|component| {
                component
                    .active_page_id()
                    .and_then(|id| component.navigation_state(id))
            })
            .is_some_and(|(_, _, can_go_forward)| can_go_forward)
    }

    pub fn take_events(&mut self) -> Vec<embed::protocol::Event> {
        std::mem::take(&mut self.events).into_iter().collect()
    }

    pub fn reload(&mut self) -> Result<(), String> {
        let (Some(component), Some(page_id)) = (
            self.component.as_ref(),
            self.component.as_ref().and_then(Component::active_page_id),
        ) else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        component.send(embed::protocol::Command::Reload { page_id })
    }

    pub fn back(&mut self) -> Result<(), String> {
        self.navigate_history(true)
    }

    pub fn forward(&mut self) -> Result<(), String> {
        self.navigate_history(false)
    }

    fn navigate_history(&mut self, back: bool) -> Result<(), String> {
        let Some(component) = self.component.as_ref() else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        let Some(page_id) = component.active_page_id() else {
            return Err("La page CEF locale n’est pas encore prête.".into());
        };
        component.send(if back {
            embed::protocol::Command::Back { page_id }
        } else {
            embed::protocol::Command::Forward { page_id }
        })
    }

    pub fn set_offscreen_renderer_authorization(
        &self,
        request_id: &str,
        lease_id: &str,
        owner_run_id: &str,
        url: Option<String>,
    ) -> Result<(), String> {
        if !self.offscreen_renderer_enabled {
            return Err("Cette surface CEF n’est pas le moteur windowless CanvasRenderer.".into());
        }
        let component = self
            .component
            .as_ref()
            .ok_or("La surface CEF CanvasRenderer n’est pas encore prête.")?;
        component.send(
            embed::protocol::Command::SetOffscreenRendererAuthorization {
                request_id: request_id.to_owned(),
                lease_id: lease_id.to_owned(),
                owner_run_id: owner_run_id.to_owned(),
                url,
            },
        )
    }

    pub fn close(&mut self) {
        // Explicit teardown (project change or retry) releases the failure latch.
        self.restart_blocked = false;
        self.error = None;
        if self.component.is_none() && self.start_receiver.is_none() && self.exit_receiver.is_none()
        {
            self.finish_close();
            return;
        }
        self.closing = true;
        if let Some(cancel) = &self.start_cancel {
            cancel.store(true, Ordering::Release);
        }
        if let Some(component) = &self.component {
            let _ = component.send(embed::protocol::Command::Close);
        }
    }

    fn poll_exit(&mut self) -> Option<String> {
        let receiver = self.exit_receiver.as_ref()?;
        match receiver.try_recv() {
            Ok(detail) => Some(detail),
            Err(TryRecvError::Disconnected) => Some("statut de sortie indisponible".to_owned()),
            Err(TryRecvError::Empty) => None,
        }
    }

    pub fn hide(&mut self) {
        if let Some(component) = self.component.as_mut() {
            let _ = component.sync(false, None, 1.0, false, None, None);
        }
    }

    fn finish_close(&mut self) {
        self.component = None;
        self.start_receiver = None;
        self.start_cancel = None;
        self.exit_receiver = None;
        self.profile = None;
        self.policy = None;
        self.offscreen_renderer_enabled = false;
        self.closing = false;
    }
}

impl Drop for CefLocalSurface {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::{CefLocalSurface, acquire_profile_lock_with_timeout};
    use std::fs::OpenOptions;
    use std::sync::mpsc;
    use std::sync::atomic::AtomicBool;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn profile_lock_timeout_does_not_acquire_after_its_deadline() {
        let path = std::env::temp_dir().join(format!(
            "track-content-cef-profile-lock-{}.tmp",
            uuid::Uuid::new_v4().simple()
        ));
        let owner = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        owner.lock().unwrap();
        let contender = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();

        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            drop(owner);
        });
        let result = acquire_profile_lock_with_timeout(
            &contender,
            &AtomicBool::new(false),
            Duration::from_millis(25),
        );
        release.join().unwrap();
        drop(contender);
        std::fs::remove_file(path).unwrap();

        assert!(result.unwrap_err().contains("reste verrouillé"));
    }

    #[test]
    fn closing_an_unused_surface_does_not_wait_for_a_nonexistent_process() {
        let mut surface = CefLocalSurface::default();
        surface.close();
        assert!(!surface.closing);
        surface.close();
        assert!(!surface.closing);
        assert!(!surface.has_view());
    }

    #[test]
    fn unexpected_exit_stays_failed_across_frame_polls_until_explicit_teardown() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut surface = CefLocalSurface::default();
        surface.exit_receiver = Some(receiver);
        sender.send("code de test".into()).unwrap();
        let ctx = eframe::egui::Context::default();
        assert!(surface.poll(&ctx).is_err());
        for _ in 0..100 {
            surface.poll(&ctx).unwrap();
            assert!(surface.restart_blocked);
            assert!(surface.failure().is_some());
            assert!(!surface.has_view());
        }
        surface.close();
        assert!(!surface.restart_blocked);
        assert!(surface.failure().is_none());
    }

    #[test]
    fn requested_close_does_not_turn_into_a_crash_or_restart_block() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut surface = CefLocalSurface::default();
        surface.exit_receiver = Some(receiver);
        surface.close();
        sender.send("code de test".into()).unwrap();
        surface.poll(&eframe::egui::Context::default()).unwrap();
        assert!(!surface.closing);
        assert!(!surface.restart_blocked);
        assert!(surface.failure().is_none());
    }

    #[test]
    fn cancelled_startup_finishes_without_consuming_the_exit_signal_twice() {
        let (started, receiver) = mpsc::sync_channel(1);
        let (exited, exit_receiver) = mpsc::sync_channel(1);
        let mut surface = CefLocalSurface::default();
        surface.start_receiver = Some(receiver);
        surface.exit_receiver = Some(exit_receiver);
        surface.close();
        started.send(Err("Démarrage annulé".to_owned())).unwrap();
        exited.send("démarrage annulé".into()).unwrap();
        surface.poll(&eframe::egui::Context::default()).unwrap();
        assert!(!surface.closing);
        assert!(surface.exit_receiver.is_none());
        assert!(surface.failure().is_none());
    }
}
