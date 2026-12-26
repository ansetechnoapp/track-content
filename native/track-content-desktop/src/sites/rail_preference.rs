//! Préférence persistée du rail du Navigateur (étendu 224 px ou compact 48 px).

use super::jobs_poll::Task;
use crate::host_window::HostWakeup;
use crate::storage::Database;

const SETTING_KEY: &str = "browser_workspace_rail_collapsed";

/// L’affichage bascule immédiatement; SQLite suit dans un worker, une écriture à
/// la fois, jusqu’à ce que la dernière valeur choisie soit enregistrée.
#[derive(Default)]
pub(super) struct RailPreference {
    collapsed: bool,
    persisted: bool,
    save: Option<Task<bool>>,
}

impl RailPreference {
    pub(super) fn collapsed(&self) -> bool {
        self.collapsed
    }

    pub(super) fn toggle(&mut self) {
        self.collapsed = !self.collapsed;
    }

    pub(super) fn load(&mut self, database: &Database) -> Result<(), String> {
        let stored = database
            .setting_value(SETTING_KEY)?
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        self.collapsed = stored;
        self.persisted = stored;
        Ok(())
    }

    /// Renvoie l’erreur d’une écriture échouée; elle n’est pas rejouée en boucle.
    pub(super) fn poll(
        &mut self,
        ctx: &HostWakeup,
        open: fn() -> Result<Database, String>,
    ) -> Option<String> {
        let mut failure = None;
        if let Some(task) = self.save.as_mut() {
            match task.try_take() {
                Ok(None) => return None,
                Ok(Some(Ok(saved))) => self.persisted = saved,
                Ok(Some(Err(error))) | Err(error) => {
                    self.persisted = self.collapsed;
                    failure = Some(error);
                }
            }
            self.save = None;
        }
        if self.persisted != self.collapsed {
            let collapsed = self.collapsed;
            match Task::spawn("sites-rail-preference", ctx.clone(), move || {
                open()?.set_setting_value(SETTING_KEY, &collapsed.into())?;
                Ok(collapsed)
            }) {
                Ok(task) => self.save = Some(task),
                Err(error) => {
                    self.persisted = self.collapsed;
                    failure = Some(error);
                }
            }
        }
        failure.map(|error| format!("Préférence du rail non enregistrée : {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    static ROOT: OnceLock<std::path::PathBuf> = OnceLock::new();

    fn open_fixture() -> Result<Database, String> {
        let root = ROOT.get_or_init(|| {
            std::env::temp_dir().join(format!("tc-rail-preference-{}", uuid::Uuid::new_v4()))
        });
        Database::open_at(root)
    }

    fn settle(preference: &mut RailPreference, open: fn() -> Result<Database, String>) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let failure = preference.poll(&HostWakeup::noop(), open);
            if failure.is_some() || preference.save.is_none() {
                return failure;
            }
            assert!(Instant::now() < deadline, "écriture de la préférence trop longue");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn collapsed_rail_survives_a_restart() {
        let mut preference = RailPreference::default();
        preference.load(&open_fixture().unwrap()).unwrap();
        assert!(!preference.collapsed());

        preference.toggle();
        assert!(preference.collapsed(), "l’affichage n’attend pas SQLite");
        assert_eq!(settle(&mut preference, open_fixture), None);

        let mut restarted = RailPreference::default();
        restarted.load(&open_fixture().unwrap()).unwrap();
        assert!(restarted.collapsed());

        // Deux bascules rapides reviennent à la valeur enregistrée sans l’inverser.
        restarted.toggle();
        restarted.toggle();
        assert_eq!(settle(&mut restarted, open_fixture), None);
        let mut reopened = RailPreference::default();
        reopened.load(&open_fixture().unwrap()).unwrap();
        assert!(reopened.collapsed());
        std::fs::remove_dir_all(ROOT.get().unwrap()).unwrap();
    }

    #[test]
    fn failed_write_is_reported_once_and_keeps_the_visible_choice() {
        let mut preference = RailPreference::default();
        preference.toggle();
        let failure = settle(&mut preference, || Err("base verrouillée".to_owned()));
        assert!(failure.is_some_and(|message| message.contains("base verrouillée")));
        assert!(preference.collapsed());
        assert_eq!(settle(&mut preference, || panic!("aucune nouvelle écriture attendue")), None);
    }
}
