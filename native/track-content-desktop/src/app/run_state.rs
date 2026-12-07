use super::{
    ArtifactRecord, Database, Duration, Instant, OperationRecord, RunPlan, RunSummary, Screen,
    TrackContentApp, TryRecvError, egui, mpsc, planner, worker,
};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct OperationsRefreshState {
    generation: u64,
    loaded_project_id: String,
    pending_project_id: Option<String>,
    #[allow(clippy::type_complexity)]
    active: Option<(
        u64,
        String,
        std::sync::mpsc::Receiver<Result<OperationsSnapshot, String>>,
    )>,
    repaint_context: Option<egui::Context>,
    plan_action_generation: u64,
    plan_action: Option<(
        PlanActionContext,
        std::sync::mpsc::Receiver<Result<PlanActionPayload, String>>,
    )>,
}

struct OperationsSnapshot {
    history: Vec<RunSummary>,
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
    latest_plan: Result<Option<RunPlan>, String>,
}

enum PlanActionContext {
    Create {
        generation: u64,
        project_id: String,
        project_title: String,
        recipe_id: String,
        brief: String,
        inputs: BTreeMap<String, String>,
        screen: Screen,
    },
    Review {
        generation: u64,
        project_id: String,
        run_id: String,
        task_id: String,
        note: String,
        approved: bool,
    },
    Open {
        generation: u64,
        initial_project_id: String,
        run_id: String,
        screen: Screen,
        brief: String,
        inputs: BTreeMap<String, String>,
        recipe_id: Option<String>,
        current_run_id: Option<String>,
    },
    Reload {
        generation: u64,
        project_id: String,
        run_id: String,
        screen: Screen,
    },
}

impl PlanActionContext {
    fn generation(&self) -> u64 {
        match self {
            Self::Create { generation, .. }
            | Self::Review { generation, .. }
            | Self::Open { generation, .. }
            | Self::Reload { generation, .. } => *generation,
        }
    }
}

enum PlanActionPayload {
    Saved(RunPlan),
    ReviewDecided(RunPlan),
    Opened {
        plan: RunPlan,
        project: Option<crate::storage::NativeProjectSummary>,
    },
    Reloaded(RunPlan),
}

impl TrackContentApp {
    fn next_plan_action_generation(&mut self) -> Option<u64> {
        if self.operations_refresh.plan_action.is_some() {
            self.shell.error = Some(
                "Une opération de plan est déjà en cours; attends son résultat avant d’en lancer une autre."
                    .to_owned(),
            );
            return None;
        }
        self.operations_refresh.plan_action_generation = self
            .operations_refresh
            .plan_action_generation
            .wrapping_add(1);
        Some(self.operations_refresh.plan_action_generation)
    }

    fn start_plan_action<F>(
        &mut self,
        context: PlanActionContext,
        thread_name: &'static str,
        pending_notice: &'static str,
        work: F,
    ) where
        F: FnOnce() -> Result<PlanActionPayload, String> + Send + 'static,
    {
        let generation = context.generation();
        let (sender, receiver) = mpsc::channel();
        self.operations_refresh.plan_action = Some((context, receiver));
        self.shell.error = None;
        self.shell.notice = Some(pending_notice.to_owned());
        let repaint_context = self.operations_refresh.repaint_context.clone();
        let spawned = std::thread::Builder::new()
            .name(thread_name.to_owned())
            .spawn(move || {
                let _ = sender.send(work());
                if let Some(ctx) = repaint_context {
                    ctx.request_repaint();
                }
            });
        if let Err(error) = spawned {
            if self
                .operations_refresh
                .plan_action
                .as_ref()
                .is_some_and(|(context, _)| context.generation() == generation)
            {
                self.operations_refresh.plan_action = None;
            }
            self.shell.error = Some(format!(
                "Impossible de démarrer l’opération de plan : {error}"
            ));
            self.shell.notice = None;
        }
    }

    pub(super) fn create_plan(&mut self) {
        self.shell.error = None;
        self.shell.notice = None;
        let Some(project_id) =
            (!self.shell.project_id.trim().is_empty()).then(|| self.shell.project_id.clone())
        else {
            self.shell.error = Some("Sélectionne d’abord un projet actif dans « Projets » pour lier le plan à son projectId.".to_owned());
            return;
        };
        let project_title = match self.canonical_active_project_title() {
            Ok(title) => title.to_owned(),
            Err(blocker) => {
                self.shell.error = Some(blocker.to_owned());
                return;
            }
        };
        self.shell.project_title = project_title.clone();
        let Some(recipe) = self.selected_recipe() else {
            self.shell.error = Some("Le catalogue ne contient aucune recette.".to_owned());
            return;
        };
        let recipe_id = recipe.id.clone();
        let brief = self.shell.brief.clone();
        let inputs = self.shell.input_values.clone();
        let plan = match planner::build_plan(&recipe, &project_id, &project_title, &brief, &inputs)
        {
            Ok(plan) => plan,
            Err(error) => {
                self.shell.error = Some(error);
                return;
            }
        };
        let Some(generation) = self.next_plan_action_generation() else {
            return;
        };
        let context = PlanActionContext::Create {
            generation,
            project_id: project_id.clone(),
            project_title: project_title.clone(),
            recipe_id,
            brief,
            inputs,
            screen: self.shell.screen,
        };
        self.start_plan_action(
            context,
            "track-plan-save",
            "Validation et enregistrement du plan…",
            move || {
                let mut database = Database::open()?;
                let canonical_projects = crate::project_registry_sync::read_canonical_projects(
                    &database.list_project_registry(false)?,
                )?;
                let canonical_project = canonical_projects
                    .into_iter()
                    .find(|project| project.project_id == project_id)
                    .ok_or_else(|| {
                        "Le projectId n’existe plus dans le registre canonique. Actualise Projets et résous le conflit d’identité avant de réessayer.".to_owned()
                    })?;
                if canonical_project.archived {
                    return Err(
                        "Le projet est archivé dans le registre canonique. Actualise Projets et active un projet disponible avant de réessayer."
                            .to_owned(),
                    );
                }
                if canonical_project.title != project_title {
                    return Err(format!(
                        "Le titre canonique a changé depuis le chargement du brief (titre actuel : « {} »). Actualise Projets et résous le conflit d’identité avant de réessayer.",
                        canonical_project.title
                    ));
                }
                let active_project = database
                    .list_projects()?
                    .into_iter()
                    .find(|project| project.project_id == project_id);
                let archived_project = database
                    .list_archived_projects()?
                    .into_iter()
                    .find(|project| project.project_id == project_id);
                if archived_project.is_some() {
                    return Err(
                        "Le projet est archivé dans la bibliothèque native. Actualise Projets et active un projet disponible avant de réessayer."
                            .to_owned(),
                    );
                }
                let project = active_project.ok_or_else(|| {
                    "Le projectId n’existe plus dans la bibliothèque native. Actualise Projets et résous le conflit d’identité avant de réessayer.".to_owned()
                })?;
                if project.title != project_title {
                    return Err(format!(
                        "Le titre natif a changé depuis le chargement du brief (titre actuel : « {} »). Actualise Projets et résous le conflit d’identité avant de réessayer.",
                        project.title
                    ));
                }
                database.save_plan(&plan)?;
                Ok(PlanActionPayload::Saved(plan))
            },
        );
    }

    pub(super) fn start_checks(&mut self, ctx: &egui::Context) {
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
        if self.shell.worker_active {
            return;
        }
        let run_id = plan.run_id.clone();
        let project_id = self.shell.project_id.clone();
        let (sender, receiver) = mpsc::channel();
        self.shell.worker_rx = Some(receiver);
        self.shell.worker_active = true;
        self.shell.worker_plan_context = Some((project_id.clone(), run_id));
        self.shell.notice = Some("Les contrôles locaux en lecture seule sont en cours…".to_owned());
        let repaint_context = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("track-local-plan-checks".to_owned())
            .spawn(move || {
                let result = worker::execute_local_checks(plan);
                let _ = sender.send(result);
                repaint_context.request_repaint();
            });
        if let Err(error) = spawned {
            self.shell.worker_rx = None;
            self.shell.worker_active = false;
            self.shell.worker_plan_context = None;
            self.shell.notice = None;
            self.shell.error = Some(format!(
                "Impossible de démarrer les contrôles locaux : {error}"
            ));
        }
    }

    pub(super) fn poll_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.shell.worker_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(plan)) => {
                let context = self.shell.worker_plan_context.take();
                self.shell.worker_active = false;
                let context_is_current = context.as_ref().is_some_and(|(project_id, run_id)| {
                    self.shell.project_id == *project_id
                        && self
                            .shell
                            .current_plan
                            .as_ref()
                            .is_some_and(|current_plan| current_plan.run_id == *run_id)
                        && plan.project_id.as_deref() == Some(project_id.as_str())
                        && plan.run_id == *run_id
                });
                if !context_is_current {
                    let (project_id, run_id) =
                        context.unwrap_or_else(|| (String::new(), plan.run_id.clone()));
                    self.shell.notice = Some(format!(
                        "Les contrôles du plan {run_id} pour le projet {project_id} sont terminés; le plan actuellement affiché a été conservé."
                    ));
                    if project_id == self.shell.project_id {
                        self.refresh_operations();
                    }
                    return;
                }
                let failed = plan.status == "checks_failed";
                self.shell.current_plan = Some(plan);
                self.shell.notice = Some(if failed {
                    "Les contrôles sont terminés avec au moins une étape en échec; consulte le détail sous chaque tâche.".to_owned()
                } else {
                    "Les contrôles locaux sont terminés. Les étapes nécessitant un agent restent en attente.".to_owned()
                });
            }
            Ok(Err(error)) => {
                let context = self.shell.worker_plan_context.take();
                self.shell.worker_active = false;
                if let Some((project_id, run_id)) = context
                    && (project_id != self.shell.project_id
                        || self
                            .shell
                            .current_plan
                            .as_ref().is_none_or(|plan| plan.run_id != run_id))
                {
                    self.shell.notice = Some(format!(
                        "Les contrôles du plan {run_id} pour le projet {project_id} ont échoué après un changement de contexte : {error}"
                    ));
                } else {
                    self.shell.notice = None;
                    self.shell.error = Some(error);
                }
            }
            Err(TryRecvError::Empty) => {
                self.shell.worker_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                let context = self.shell.worker_plan_context.take();
                self.shell.worker_active = false;
                let detail = context
                    .map(|(project_id, run_id)| {
                        format!(
                            "Le worker des contrôles du plan {run_id} pour le projet {project_id} s’est arrêté avant de transmettre son état."
                        )
                    })
                    .unwrap_or_else(|| {
                        "Le worker des contrôles s’est arrêté avant de transmettre son état."
                            .to_owned()
                    });
                self.shell.notice = None;
                self.shell.error = Some(detail);
            }
        }
    }

    fn refresh_history(&mut self) {
        self.refresh_operations();
    }

    pub(super) fn refresh_operations(&mut self) {
        self.shell.error = None;
        self.scripts.history.clear();
        let project_id = self.shell.project_id.clone();
        if project_id.trim().is_empty() || project_id != self.operations_refresh.loaded_project_id {
            self.shell.operations.clear();
            self.shell.artifacts.clear();
            self.shell.home_latest_plan = None;
        }
        self.operations_refresh.generation = self.operations_refresh.generation.wrapping_add(1);
        self.operations_refresh.pending_project_id = Some(project_id);
        self.start_operations_refresh();
        if self.scripts.bridge.is_some() {
            self.send_script_request("scripts.history", "runs", json!({
                "project_id": if self.shell.project_id.trim().is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }
            }));
        }
    }

    fn plan_action_context_is_current(&self, context: &PlanActionContext) -> bool {
        match context {
            PlanActionContext::Create {
                project_id,
                project_title,
                recipe_id,
                brief,
                inputs,
                screen,
                ..
            } => {
                self.shell.project_id == *project_id
                    && self.shell.project_title == *project_title
                    && self.shell.brief == *brief
                    && self.shell.input_values == *inputs
                    && self.shell.screen == *screen
                    && self
                        .selected_recipe()
                        .is_some_and(|recipe| recipe.id == *recipe_id)
            }
            PlanActionContext::Review {
                project_id,
                run_id,
                task_id,
                note,
                ..
            } => {
                self.shell.project_id == *project_id
                    && self
                        .shell
                        .current_plan
                        .as_ref()
                        .is_some_and(|plan| plan.run_id == *run_id)
                    && self
                        .shell
                        .review_notes
                        .get(task_id)
                        .map(String::as_str)
                        .unwrap_or_default()
                        == note.as_str()
            }
            PlanActionContext::Open {
                initial_project_id,
                screen,
                brief,
                inputs,
                recipe_id,
                current_run_id,
                ..
            } => {
                self.shell.project_id == *initial_project_id
                    && self.shell.screen == *screen
                    && self.shell.brief == *brief
                    && self.shell.input_values == *inputs
                    && self
                        .selected_recipe()
                        .is_some_and(|recipe| Some(recipe.id.as_str()) == recipe_id.as_deref())
                    && self
                        .shell
                        .current_plan
                        .as_ref()
                        .map(|plan| plan.run_id.as_str())
                        == current_run_id.as_deref()
            }
            PlanActionContext::Reload {
                project_id,
                run_id,
                screen,
                ..
            } => {
                self.shell.project_id == *project_id
                    && self.shell.screen == *screen
                    && self
                        .shell
                        .current_plan
                        .as_ref()
                        .is_some_and(|plan| plan.run_id == *run_id)
            }
        }
    }

    fn poll_plan_action(&mut self, ctx: &egui::Context) {
        let Some((context, receiver)) = self.operations_refresh.plan_action.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => {
                if context.generation() != self.operations_refresh.plan_action_generation {
                    return;
                }
                let current = self.plan_action_context_is_current(&context);
                match (context, result) {
                    (PlanActionContext::Create { .. }, Ok(PlanActionPayload::Saved(plan)))
                        if current =>
                    {
                        self.shell.notice =
                            Some("Le plan a été enregistré sur cet ordinateur.".to_owned());
                        self.shell.current_plan = Some(plan);
                        self.shell.review_notes.clear();
                        self.shell.production_stage = 2;
                        self.shell.error = None;
                        self.refresh_operations();
                    }
                    (
                        PlanActionContext::Create { project_id, .. },
                        Ok(PlanActionPayload::Saved(_)),
                    ) => {
                        self.shell.notice = Some(format!(
                            "Le plan préparé pour le projet {project_id} a été enregistré; le contexte et le brouillon actuellement affichés sont conservés."
                        ));
                        self.refresh_operations();
                    }
                    (
                        PlanActionContext::Review { approved, .. },
                        Ok(PlanActionPayload::ReviewDecided(plan)),
                    ) if current => {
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
                    (
                        PlanActionContext::Review {
                            project_id,
                            run_id,
                            task_id,
                            ..
                        },
                        Ok(PlanActionPayload::ReviewDecided(_)),
                    ) => {
                        self.shell.notice = Some(format!(
                            "La décision de la tâche {task_id} du plan {run_id} (projet {project_id}) a été enregistrée; le contexte actuellement affiché est conservé."
                        ));
                        if project_id == self.shell.project_id {
                            self.refresh_history();
                        }
                    }
                    (PlanActionContext::Reload { .. }, Ok(PlanActionPayload::Reloaded(plan)))
                        if current =>
                    {
                        self.shell.current_plan = Some(plan);
                        self.shell.error = None;
                        self.shell.notice = Some("Plan rechargé depuis la base locale.".to_owned());
                    }
                    (
                        PlanActionContext::Open { .. },
                        Ok(PlanActionPayload::Opened { plan, project }),
                    ) if current => self.apply_opened_run(plan, project),
                    (
                        PlanActionContext::Open { run_id, .. },
                        Ok(PlanActionPayload::Opened { .. }),
                    ) => {
                        self.shell.notice = Some(format!(
                            "Le plan {run_id} a été lu, mais le formulaire ou le projet affiché a changé pendant le chargement; ces modifications ont été conservées. Rouvre le plan si tu veux le charger."
                        ));
                    }
                    (_, Err(error)) if current => {
                        self.shell.error = Some(error);
                        self.shell.notice = None;
                    }
                    _ => {}
                }
            }
            Err(TryRecvError::Empty) => {
                self.operations_refresh.plan_action = Some((context, receiver));
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                if context.generation() == self.operations_refresh.plan_action_generation
                    && self.plan_action_context_is_current(&context)
                {
                    self.shell.error = Some(
                        "L’opération de plan s’est interrompue avant de transmettre son résultat."
                            .to_owned(),
                    );
                    self.shell.notice = None;
                }
            }
        }
    }

    fn start_operations_refresh(&mut self) {
        if self.operations_refresh.active.is_some() {
            return;
        }
        let Some(project_id) = self.operations_refresh.pending_project_id.take() else {
            return;
        };
        let generation = self.operations_refresh.generation;
        let (sender, receiver) = mpsc::channel();
        let repaint_context = self.operations_refresh.repaint_context.clone();
        let worker_project_id = project_id.clone();
        self.operations_refresh.active = Some((generation, project_id.clone(), receiver));
        let spawned = std::thread::Builder::new()
            .name("track-operations-refresh".to_owned())
            .spawn(move || {
                let result = Database::open().and_then(|database| {
                    let history = database.recent_runs()?;
                    let (operations, artifacts, latest_plan) =
                        if worker_project_id.trim().is_empty() {
                            (Vec::new(), Vec::new(), Ok(None))
                        } else {
                            let operations = database.list_operations(&worker_project_id)?;
                            let artifacts = database.list_artifacts(&worker_project_id)?;
                            let latest_plan = history
                                .iter()
                                .find(|run| {
                                    run.project_id.as_deref() == Some(worker_project_id.as_str())
                                })
                                .map(|run| database.load_plan(&run.run_id))
                                .transpose();
                            (operations, artifacts, latest_plan)
                        };
                    Ok(OperationsSnapshot {
                        history,
                        operations,
                        artifacts,
                        latest_plan,
                    })
                });
                let _ = sender.send(result);
                if let Some(ctx) = repaint_context {
                    ctx.request_repaint();
                }
            });
        if let Err(error) = spawned {
            self.operations_refresh.active = None;
            if generation == self.operations_refresh.generation
                && project_id == self.shell.project_id
            {
                self.shell.error = Some(format!(
                    "Impossible de démarrer le chargement de l’historique et des opérations : {error}"
                ));
            }
        }
    }

    pub(super) fn poll_operations_refresh(&mut self, ctx: &egui::Context) {
        self.operations_refresh.repaint_context = Some(ctx.clone());
        self.poll_plan_action(ctx);
        let Some((generation, project_id, receiver)) = self.operations_refresh.active.take() else {
            self.start_operations_refresh();
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(snapshot)) => {
                if generation == self.operations_refresh.generation
                    && project_id == self.shell.project_id
                {
                    self.shell.history = snapshot.history;
                    self.shell.operations = snapshot.operations;
                    self.shell.artifacts = snapshot.artifacts;
                    self.operations_refresh.loaded_project_id = project_id.clone();
                    match snapshot.latest_plan {
                        Ok(latest_plan) => {
                            self.shell.home_latest_plan = latest_plan;
                            self.shell.error = None;
                        }
                        Err(error) => {
                            self.shell.error = Some(format!(
                                "L’historique et les opérations sont chargés, mais le dernier plan du projet n’a pas pu être lu : {error}"
                            ));
                        }
                    }
                }
            }
            Ok(Err(error)) => {
                if generation == self.operations_refresh.generation
                    && project_id == self.shell.project_id
                {
                    self.shell.error = Some(error);
                }
            }
            Err(TryRecvError::Empty) => {
                self.operations_refresh.active = Some((generation, project_id, receiver));
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                if generation == self.operations_refresh.generation
                    && project_id == self.shell.project_id
                {
                    self.shell.error = Some(
                        "Le chargement de l’historique et des opérations s’est arrêté sans résultat."
                            .to_owned(),
                    );
                }
            }
        }
        self.start_operations_refresh();
        if self.operations_refresh.active.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    pub(super) fn refresh_home_snapshot(&mut self) {
        self.refresh_operations();
        self.shell.home_snapshot_project_id = self.shell.project_id.clone();
        self.shell.home_snapshot_refreshed_at = Some(Instant::now());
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
        let project_id = self.shell.project_id.clone();
        let note = self
            .shell
            .review_notes
            .get(task_id)
            .cloned()
            .unwrap_or_default();
        let Some(generation) = self.next_plan_action_generation() else {
            return;
        };
        let operation_task_id = task_id.to_owned();
        let context = PlanActionContext::Review {
            generation,
            project_id,
            run_id: run_id.clone(),
            task_id: task_id.to_owned(),
            note: note.clone(),
            approved,
        };
        self.start_plan_action(
            context,
            "track-plan-review",
            "Enregistrement de la décision humaine…",
            move || {
                let plan = Database::open()?.decide_human_review(
                    &run_id,
                    &operation_task_id,
                    approved,
                    &note,
                )?;
                Ok(PlanActionPayload::ReviewDecided(plan))
            },
        );
    }

    fn apply_opened_run(
        &mut self,
        plan: RunPlan,
        project: Option<crate::storage::NativeProjectSummary>,
    ) {
        let mut activation_error = None;
        if let Some(project) = project.as_ref()
            && let Err(error) = self.try_activate_project_identity(
                &project.project_id,
                &project.title,
                project.draft_id.as_deref().unwrap_or_default(),
            )
        {
            self.shell.error = Some(error);
            self.shell.notice = None;
            return;
        } else if project.is_some() {
            activation_error = self.shell.error.clone();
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
        let has_project_identity = plan.project_id.is_some();
        self.shell.current_plan = Some(plan);
        self.shell.production_stage = 2;
        self.shell.screen = Screen::Production;
        self.shell.error = activation_error;
        self.shell.notice = Some(if has_project_identity {
            "Plan chargé depuis l’historique et projet exact activé par projectId.".to_owned()
        } else {
            "Plan historique chargé en lecture seule : aucun projectId n’a été conservé, il ne peut pas être repris ni rattaché par titre.".to_owned()
        });
    }

    pub(super) fn open_run(&mut self, run_id: &str) {
        let Some(generation) = self.next_plan_action_generation() else {
            return;
        };
        let run_id = run_id.to_owned();
        let initial_project_id = self.shell.project_id.clone();
        let screen = self.shell.screen;
        let brief = self.shell.brief.clone();
        let inputs = self.shell.input_values.clone();
        let recipe_id = self.selected_recipe().map(|recipe| recipe.id.clone());
        let current_run_id = self
            .shell
            .current_plan
            .as_ref()
            .map(|plan| plan.run_id.clone());
        let context = PlanActionContext::Open {
            generation,
            initial_project_id,
            run_id: run_id.clone(),
            screen,
            brief,
            inputs,
            recipe_id,
            current_run_id,
        };
        self.start_plan_action(
            context,
            "track-plan-open",
            "Chargement du plan et de son projet lié…",
            move || {
                let database = Database::open()?;
                let plan = database.load_plan(&run_id)?;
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
                Ok(PlanActionPayload::Opened { plan, project })
            },
        );
    }

    pub(super) fn reload_current_run(&mut self, run_id: &str) {
        let Some(generation) = self.next_plan_action_generation() else {
            return;
        };
        let project_id = self.shell.project_id.clone();
        let requested_run_id = run_id.to_owned();
        let context = PlanActionContext::Reload {
            generation,
            project_id: project_id.clone(),
            run_id: requested_run_id.clone(),
            screen: self.shell.screen,
        };
        self.start_plan_action(
            context,
            "track-plan-reload",
            "Rechargement du plan depuis la base locale…",
            move || {
                let plan = Database::open()?.load_plan(&requested_run_id)?;
                if plan.project_id.as_deref() != Some(project_id.as_str()) {
                    return Err(
                        "Rechargement refusé : le plan ne correspond pas exactement au projectId actif."
                            .to_owned(),
                    );
                }
                Ok(PlanActionPayload::Reloaded(plan))
            },
        );
    }

    pub(super) fn plan_matches_active_project(&self, plan: &RunPlan) -> bool {
        !self.shell.project_id.trim().is_empty()
            && plan.project_id.as_deref() == Some(self.shell.project_id.as_str())
    }
}
