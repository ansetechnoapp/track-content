use super::*;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("tc-engine-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn only_a_browser_built_for_capture_paints_the_scene_offscreen() {
    let folder = Folder::new();
    assert!(!supports_capture(&folder.0));
    std::fs::write(folder.0.join("runtime.json"), br#"{"offscreen_capture":true}"#).unwrap();
    assert!(!supports_capture(&folder.0), "le programme manque");
    std::fs::write(folder.0.join("track-content-browser.exe"), b"exe").unwrap();
    assert!(supports_capture(&folder.0));
    std::fs::write(folder.0.join("runtime.json"), br#"{"protocol_version":10}"#).unwrap();
    assert!(!supports_capture(&folder.0), "un composant plus ancien passe par Edge");
}

#[test]
fn the_first_failure_is_the_one_reported() {
    let failure = FirstError::default();
    failure.record("FFmpeg a refusé ce média.".into());
    failure.record(CANCELLED.into());
    assert_eq!(failure.into_result(), Err("FFmpeg a refusé ce média.".into()));
    assert_eq!(FirstError::default().into_result(), Ok(()));
}

#[test]
fn abandoned_work_is_removed_without_touching_a_running_export() {
    let folder = Folder::new();
    let running = folder.0.join(format!("{WORK_PREFIX}en-cours"));
    let foreign = folder.0.join("autre-dossier");
    std::fs::create_dir_all(&running).unwrap();
    std::fs::create_dir_all(&foreign).unwrap();
    remove_abandoned(&folder.0);
    assert!(running.is_dir() && foreign.is_dir());
}

#[test]
fn exports_use_several_workers_without_flooding_the_machine() {
    assert!((2..=4).contains(&worker_count()));
    assert!((1..=2).contains(&scene_worker_count()));
}
