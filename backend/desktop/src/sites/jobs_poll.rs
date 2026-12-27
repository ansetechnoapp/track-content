//! One-shot worker results for UI-owned Sites work.
//!
//! A workspace must keep at most one task of a given kind in flight. The
//! bounded result channel carries exactly one terminal value; UI code only
//! calls `try_take` and never waits for the worker.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

pub(super) struct Task<T> {
    receiver: Receiver<Result<T, String>>,
}

impl<T> Task<T> {
    pub(super) fn spawn<F>(
        name: &str,
        wakeup: crate::host_window::HostWakeup,
        work: F,
    ) -> Result<Self, String>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, String> + Send + 'static,
    {
        let (sender, receiver) = mpsc::sync_channel(1);
        let worker_name = name.to_owned();
        thread::Builder::new()
            .name(worker_name.clone())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
                    .unwrap_or_else(|_| {
                        Err(format!(
                            "Le worker {worker_name} s’est arrêté après une panique."
                        ))
                    });
                let _ = sender.send(result);
                wakeup.request_repaint();
            })
            .map_err(|error| format!("Impossible de démarrer le worker {name} : {error}"))?;
        Ok(Self { receiver })
    }

    pub(super) fn try_take(&mut self) -> Result<Option<Result<T, String>>, String> {
        match self.receiver.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err("Le worker s’est arrêté sans renvoyer de résultat.".to_owned())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Task;
    use std::{sync::mpsc, time::Duration};

    #[test]
    fn completed_worker_publishes_its_result() {
        let mut task = Task::spawn(
            "sites-poll-result-test",
            crate::host_window::HostWakeup::noop(),
            || Ok(7_u8),
        )
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);

        loop {
            if let Some(result) = task.try_take().unwrap() {
                assert_eq!(result.unwrap(), 7);
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "worker result timed out"
            );
            std::thread::yield_now();
        }
    }

    #[test]
    fn polling_a_blocked_worker_returns_without_waiting() {
        let (started_tx, started_rx) = mpsc::sync_channel(1);
        let (release_tx, release_rx) = mpsc::sync_channel(1);
        let mut task = Task::spawn(
            "sites-poll-test",
            crate::host_window::HostWakeup::noop(),
            move || {
                started_tx.send(()).unwrap();
                release_rx
                    .recv()
                    .map_err(|_| "Le test n’a pas libéré le worker.".to_owned())?;
                Ok(7_u8)
            },
        )
        .unwrap();
        started_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("le worker doit atteindre son point de blocage");

        let (polled_tx, polled_rx) = mpsc::sync_channel(1);
        let poll_thread = std::thread::spawn(move || {
            let _ = polled_tx.send(task.try_take());
        });
        let polled = polled_rx.recv_timeout(Duration::from_millis(250));
        release_tx.send(()).unwrap();
        poll_thread.join().unwrap();

        assert_eq!(polled.unwrap().unwrap(), None);
    }
}
