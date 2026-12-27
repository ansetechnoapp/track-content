//! Processus de l'export : tous dans un même groupe, arrêtés ensemble.
//!
//! Le groupe est un Job Object Windows « tué à la fermeture ». Une annulation, une erreur dans un
//! segment ou la disparition de Desktop arrêtent donc aussi FFmpeg, Node et leurs navigateurs.
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

pub const CANCELLED: &str = "Rendu annulé.";
const MAX_DIAGNOSTIC_BYTES: usize = 64 * 1024;

pub struct Finished {
    pub stdout: Vec<u8>,
    pub stderr: String,
}

pub struct ExportProcesses {
    group: group::ProcessGroup,
    stopped: AtomicBool,
}

impl ExportProcesses {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            group: group::ProcessGroup::create()?,
            stopped: AtomicBool::new(false),
        })
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// Arrête tout de suite chaque processus du groupe et refuse les suivants.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        self.group.terminate();
    }

    pub fn spawn(&self, command: &mut Command, purpose: &str) -> Result<Child, String> {
        if self.is_stopped() {
            return Err(CANCELLED.into());
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("{purpose} : démarrage impossible ({error})."))?;
        // Une commande très brève peut être terminée avant d'entrer dans le groupe.
        let joined = match self.group.add(&child) {
            Err(_) if matches!(child.try_wait(), Ok(Some(_))) => Ok(()),
            joined => joined,
        };
        // Un arrêt survenu entre le contrôle et l'entrée dans le groupe l'aurait manqué.
        if joined.is_err() || self.is_stopped() {
            let _ = child.kill();
            let _ = child.wait();
            joined?;
            return Err(CANCELLED.into());
        }
        Ok(child)
    }

    /// Exécute une commande jusqu'au bout ; l'échec porte la fin de ses diagnostics.
    pub fn run(&self, command: &mut Command, purpose: &str) -> Result<Finished, String> {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = self.spawn(command, purpose)?;
        let diagnostics = collect_stderr(&mut child);
        let mut stdout = Vec::new();
        if let Some(mut pipe) = child.stdout.take() {
            let _ = pipe.read_to_end(&mut stdout);
        }
        let stderr = self.finish(child, diagnostics, purpose)?;
        Ok(Finished { stdout, stderr })
    }

    /// Attend la fin d'un processus déjà alimenté et rend ses diagnostics.
    pub fn finish(
        &self,
        mut child: Child,
        diagnostics: std::thread::JoinHandle<String>,
        purpose: &str,
    ) -> Result<String, String> {
        drop(child.stdin.take());
        let status = child
            .wait()
            .map_err(|error| format!("{purpose} : suivi impossible ({error})."))?;
        let stderr = diagnostics.join().unwrap_or_default();
        if self.is_stopped() {
            return Err(CANCELLED.into());
        }
        if status.success() {
            return Ok(stderr);
        }
        let lines: Vec<&str> = stderr.lines().filter(|line| !line.trim().is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(6)..].join(" | ");
        Err(format!("{purpose} : échec ({status}). {tail}"))
    }
}

/// Garde les derniers diagnostics d'un processus sans jamais bloquer sa sortie d'erreur.
pub fn collect_stderr(child: &mut Child) -> std::thread::JoinHandle<String> {
    let pipe = child.stderr.take();
    std::thread::spawn(move || {
        let mut tail: Vec<u8> = Vec::new();
        let mut buffer = [0u8; 8192];
        if let Some(mut pipe) = pipe {
            while let Ok(count) = pipe.read(&mut buffer) {
                if count == 0 {
                    break;
                }
                tail.extend_from_slice(&buffer[..count]);
                let excess = tail.len().saturating_sub(MAX_DIAGNOSTIC_BYTES);
                tail.drain(..excess);
            }
        }
        String::from_utf8_lossy(&tail).into_owned()
    })
}

#[cfg(windows)]
mod group {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub struct ProcessGroup(HANDLE);

    // SAFETY: un descripteur de Job Object s'utilise depuis n'importe quel fil d'exécution.
    unsafe impl Send for ProcessGroup {}
    // SAFETY: les appels du noyau sur ce descripteur sont eux-mêmes synchronisés.
    unsafe impl Sync for ProcessGroup {}

    impl ProcessGroup {
        pub fn create() -> Result<Self, String> {
            // SAFETY: attributs et nom nuls demandent un objet anonyme non héritable.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(last_error());
            }
            let group = Self(handle);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: `limits` a exactement le type et la taille attendus par cette classe.
            let configured = unsafe {
                SetInformationJobObject(
                    group.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if configured == 0 {
                return Err(last_error());
            }
            Ok(group)
        }

        pub fn add(&self, child: &Child) -> Result<(), String> {
            // SAFETY: les deux descripteurs restent valides pendant l'appel.
            let added = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle() as HANDLE) };
            if added == 0 { Err(last_error()) } else { Ok(()) }
        }

        pub fn terminate(&self) {
            // SAFETY: le descripteur appartient à cette valeur.
            unsafe { TerminateJobObject(self.0, 1) };
        }
    }

    impl Drop for ProcessGroup {
        fn drop(&mut self) {
            // SAFETY: descripteur possédé, fermé une seule fois.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn last_error() -> String {
        format!(
            "Groupe de processus de l’export indisponible : {}",
            std::io::Error::last_os_error()
        )
    }
}

#[cfg(not(windows))]
mod group {
    use std::process::Child;

    pub struct ProcessGroup;

    impl ProcessGroup {
        pub fn create() -> Result<Self, String> {
            Err("L’export du Studio est disponible dans l’application Desktop Windows.".into())
        }
        pub fn add(&self, _child: &Child) -> Result<(), String> {
            Ok(())
        }
        pub fn terminate(&self) {}
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn stopping_the_group_interrupts_a_running_command_and_refuses_new_ones() {
        let processes = ExportProcesses::new().unwrap();
        let started = Instant::now();
        std::thread::scope(|scope| {
            let running = scope.spawn(|| {
                let mut command = crate::system_command::background_command("ping.exe");
                command.args(["-n", "30", "127.0.0.1"]);
                processes.run(&mut command, "Attente").map(|_| ())
            });
            std::thread::sleep(Duration::from_millis(300));
            processes.stop();
            assert_eq!(running.join().unwrap(), Err(CANCELLED.to_owned()));
        });
        assert!(started.elapsed() < Duration::from_secs(10));
        let mut late = crate::system_command::background_command("ping.exe");
        assert!(processes.run(&mut late, "Trop tard").is_err());
    }

    #[test]
    fn a_failed_command_reports_its_own_diagnostics() {
        let processes = ExportProcesses::new().unwrap();
        let mut command = crate::system_command::background_command("cmd.exe");
        command.args(["/C", "echo raison precise 1>&2 & exit 3"]);
        let error = processes.run(&mut command, "Essai").map(|_| ()).unwrap_err();
        assert!(error.contains("raison precise"), "{error}");
    }
}
