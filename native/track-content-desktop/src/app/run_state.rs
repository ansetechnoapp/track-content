use super::{
    Database, Duration, Instant, RunPlan, Screen, TrackContentApp, TryRecvError, mpsc, planner,
    worker,
};
use serde_json::json;

impl TrackContentApp {
    pub(super) fn create_plan(&mut self) {
        self.shell.error = None;
        self.shell.notice = None;
        let Some(project_id) =
            (!self.shell.project_id.trim().is_empty()).then(|| self.shell.project_id.clone())
        else {
            self.shell.error = Some("Sélectionne d’abord un projet actif dans « Projets » pour lier le plan à son projectId.".to_owned());
            return;
        };
        let project = match Database::open().and_then(|database| database.list_projects()) {
            Ok(projects) => projects
                .into_iter()
                .find(|project| project.project_id == project_id),
            Err(error) => {
                self.shell.error = Some(error);
                return;
            }
        };
        let Some(project) = project else {
            self.shell.error = Some("Le projet actif n’existe plus ou est archivé. Actualise la bibliothèque avant de créer un plan.".to_owned());
            return;
        };
        if self.shell.project_title != project.title {
            self.shell.error = Some(format!(
                "Le titre doit correspondre exactement au projet actif « {} ».",
                project.title
            ));
            return;
        }
        let Some(recipe) = self.selected_recipe() else {
            self.shell.error = Some("Le catalogue ne contient aucune recette.".to_owned());
            return;
        };
        match planner::build_plan(
            &recipe,
            &project_id,
            &self.shell.project_title,
            &self.shell.brief,
            &self.shell.input_values,
        ) {
            Ok(plan) => match Database::open().and_then(|mut database| database.save_plan(&plan)) {
                Ok(()) => {
                    self.shell.notice =
                        Some("Le plan a été enregistré sur cet ordinateur.".to_owned());
                    self.shell.current_plan = Some(plan);
                    self.shell.review_notes.clear();
                    self.shell.production_stage = 2;
                }
                Err(error) => self.shell.error = Some(error),
            },
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn start_checks(&mut self) {
        self.shell.error = None;
        self.shell.notice = None;
        let Some(plan) = self.shell.current_plan.clone() else {
            self.shell.error =
                Some("Construis ou ouvre un plan avant de lancer les contrôles.".to_owned());
            return;
        };
        if !self.plan_matches_active_project(&plan) {
            self.shell.error = Some("Ce plan n’est pas lié au projectId actif. Ouvre le projet exact depuis l’historique ou recrée un plan lié avant de le reprendre.".to_owned());
            return;
        }
        if !plan.tasks.iter().any(|task| task.local_operation.is_some()) {
            self.shell.notice = Some(
                "Cette recette ne contient pas encore d’opération locale automatisée.".to_owned(),
            );
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.shell.worker_rx = Some(receiver);
        self.shell.worker_active = true;
        self.shell.notice = Some("Les contrôles locaux en lecture seule sont en cours…".to_owned());
        std::thread::spawn(move || {
            let result = worker::execute_local_checks(plan);
            let _ = sender.send(result);
        });
    }

    pub(super) fn poll_worker(&mut self) {
        let Some(receiver) = self.shell.worker_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(plan)) => {
                if !self.plan_matches_active_project(&plan) {
                    self.shell.worker_active = false;
                    self.shell.notice = Some("Les contrôles terminés appartiennent à un autre projectId; le résultat reste dans son historique et n’a pas remplacé le plan du projet actif.".to_owned());
                    return;
                }
                let failed = plan.status == "checks_failed";
                self.shell.current_plan = Some(plan);
                self.shell.worker_active = false;
                self.shell.notice = Some(if failed {
                    "Les contrôles sont terminés avec au moins une étape en échec; consulte le détail sous chaque tâche.".to_owned()
                } else {
                    "Les contrôles locaux sont terminés. Les étapes nécessitant un agent restent en attente.".to_owned()
                });
            }
            Ok(Err(error)) => {
                self.shell.worker_active = false;
                self.shell.error = Some(error);
            }
            Err(TryRecvError::Empty) => self.shell.worker_rx = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.shell.worker_active = false;
                self.shell.error =
                    Some("Le worker s’est arrêté avant de transmettre son état.".to_owned());
            }
        }
    }

    fn refresh_history(&mut self) {
        self.shell.error = None;
        match Database::open().and_then(|database| database.recent_runs()) {
            Ok(history) => self.shell.history = history,
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn refresh_operations(&mut self) {
        self.refresh_history();
        self.scripts.history.clear();
        if self.shell.project_id.trim().is_empty() {
            self.shell.operations.clear();
            self.shell.artifacts.clear();
        } else {
            match Database::open().and_then(|database| {
                Ok((
                    database.list_operations(&self.shell.project_id)?,
                    database.list_artifacts(&self.shell.project_id)?,
                ))
            }) {
                Ok((operations, artifacts)) => {
                    self.shell.operations = operations;
                    self.shell.artifacts = artifacts;
                }
                Err(error) => self.shell.error = Some(error),
            }
        }
        if self.scripts.bridge.is_some() {
            self.send_script_request("scripts.history", "runs", json!({
                "project_id": if self.shell.project_id.trim().is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }
            }));
        }
    }

    pub(super) fn refresh_home_snapshot(&mut self) {
        self.refresh_operations();
        self.shell.home_snapshot_project_id = self.shell.project_id.clone();
        self.shell.home_snapshot_refreshed_at = Some(Instant::now());
        self.shell.home_latest_plan = self
            .shell
            .history
            .iter()
            .find(|run| run.project_id.as_deref() == Some(self.shell.project_id.as_str()))
            .and_then(|run| {
                Database::open()
                    .and_then(|database| database.load_plan(&run.run_id))
                    .ok()
            });
    }

    pub(super) fn refresh_home_snapshot_if_needed(&mut self) {
        let project_changed = self.shell.home_snapshot_project_id != self.shell.project_id;
        let stale = self
            .shell
            .home_snapshot_refreshed_at
            .is_none_or(|refreshed| refreshed.elapsed() >= Duration::from_secs(15));
        if project_changed || stale {
            self.refresh_home_snapshot();
        }
    }

    pub(super) fn decide_review(&mut self, task_id: &str, approved: bool) {
        let Some(plan) = self.shell.current_plan.as_ref() else {
            return;
        };
        if !self.plan_matches_active_project(plan) {
            self.shell.error = Some(
                "La décision est bloquée : ce plan n’appartient pas au projectId actif.".to_owned(),
            );
            return;
        }
        let run_id = plan.run_id.clone();
        let note = self
            .shell
            .review_notes
            .get(task_id)
            .cloned()
            .unwrap_or_default();
        match Database::open().and_then(|mut database| {
            database.decide_human_review(&run_id, task_id, approved, &note)
        }) {
            Ok(plan) => {
                self.shell.current_plan = Some(plan);
                self.shell.notice = Some(if approved {
                    "Plan approuvé et décision enregistrée. Aucun montage n’a été exécuté."
                        .to_owned()
                } else {
                    "Cette version est refusée et le plan est bloqué. La note a été enregistrée."
                        .to_owned()
                });
                self.shell.error = None;
                self.refresh_history();
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn open_run(&mut self, run_id: &str) {
        let loaded = Database::open().and_then(|database| {
            let plan = database.load_plan(run_id)?;
            let project = if let Some(project_id) = plan.project_id.as_deref() {
                Some(
                    database
                        .list_projects()?
                        .into_iter()
                        .find(|project| project.project_id == project_id)
                        .ok_or_else(|| {
                            format!(
                                "Le projet {project_id} lié à ce plan n’existe plus ou est archivé."
                            )
                        })?,
                )
            } else {
                None
            };
            Ok((plan, project))
        });
        match loaded {
            Ok((plan, project)) => {
                if let Some(project) = project.as_ref() {
                    self.activate_project(project);
                    if self.shell.project_id != project.project_id {
                        return;
                    }
                }
                self.shell.project_title = project
                    .map(|project| project.title.clone())
                    .unwrap_or_else(|| plan.project_title.clone());
                self.shell.brief = plan.brief.clone();
                if let Some(index) = self
                    .shell
                    .recipes
                    .iter()
                    .position(|recipe| recipe.id == plan.recipe_id)
                {
                    self.shell.selected_recipe = index;
                }
                self.shell.input_values = plan.inputs.clone();
                self.shell.review_notes.clear();
                self.shell.current_plan = Some(plan);
                self.shell.production_stage = 2;
                self.shell.screen = Screen::Production;
                self.shell.error = None;
                self.shell.notice = Some(
                    if self
                        .shell
                        .current_plan
                        .as_ref()
                        .is_some_and(|plan| plan.project_id.is_none())
                    {
                        "Plan historique chargé en lecture seule : aucun projectId n’a été conservé, il ne peut pas être repris ni rattaché par titre.".to_owned()
                    } else {
                        "Plan chargé depuis l’historique et projet exact activé par projectId."
                            .to_owned()
                    },
                );
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn reload_current_run(&mut self, run_id: &str) {
        match Database::open().and_then(|database| database.load_plan(run_id)) {
            Ok(plan) => {
                if plan.project_id.as_deref() != Some(self.shell.project_id.as_str()) {
                    self.shell.error = Some("Rechargement refusé : le plan ne correspond pas exactement au projectId actif.".to_owned());
                    return;
                }
                self.shell.current_plan = Some(plan);
                self.shell.error = None;
                self.shell.notice = Some("Plan rechargé depuis la base locale.".to_owned());
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn plan_matches_active_project(&self, plan: &RunPlan) -> bool {
        !self.shell.project_id.trim().is_empty()
            && plan.project_id.as_deref() == Some(self.shell.project_id.as_str())
    }
}
