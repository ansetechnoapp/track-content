use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Default)]
pub struct HostWakeup {
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl HostWakeup {
    pub fn noop() -> Self {
        Self { notify: None }
    }

    pub fn from_callback(callback: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            notify: Some(Arc::new(callback)),
        }
    }

    pub fn request_repaint(&self) {
        if let Some(notify) = &self.notify {
            notify();
        }
    }

    pub fn request_repaint_after(&self, delay: Duration) {
        if delay <= Duration::from_millis(50) {
            self.request_repaint();
        }
    }
}
