use crate::catalog;
use crate::domain::{RecipeManifest, RunPlan, RunSummary};
use crate::{planner, storage::Database, worker};
use eframe::egui;
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Production,
    History,
}

pub struct TrackContentApp {
    recipes: Vec<RecipeManifest>,
    selected_recipe: usize,
    screen: Screen,
    project_title: String,
    brief: String,
    input_values: BTreeMap<String, String>,
    review_notes: BTreeMap<String, String>,
    current_plan: Option<RunPlan>,
    history: Vec<RunSummary>,
    error: Option<String>,
    notice: Option<String>,
    worker_rx: Option<Receiver<Result<RunPlan, String>>>,
    worker_active: bool,
}

impl TrackContentApp {
    pub fn new() -> Self {
        let mut app = match catalog::load_recipes() {
            Ok(recipes) => Self {
                recipes, selected_recipe: 0, screen: Screen::Production,
                project_title: String::new(), brief: String::new(), input_values: BTreeMap::new(),
                review_notes: BTreeMap::new(),
                current_plan: None, history: Vec::new(), error: None, notice: None,
                worker_rx: None, worker_active: false,
            },
            Err(error) => Self {
                recipes: Vec::new(), selected_recipe: 0, screen: Screen::Production,
                project_title: String::new(), brief: String::new(), input_values: BTreeMap::new(),
                review_notes: BTreeMap::new(),
                current_plan: None, history: Vec::new(), error: Some(error), notice: None,
                worker_rx: None, worker_active: false,
            },
        };
        match Database::open().and_then(|mut database| database.recover_interrupted()) {
            Ok(0) => {}
            Ok(count) => app.notice = Some(format!("{count} exécution(s) interrompue(s) récupérée(s). Relance les contrôles pour les reprendre.")),
            Err(error) if app.error.is_none() => app.error = Some(error),
            Err(_) => {}
        }
        app
    }

    fn selected_recipe(&self) -> Option<RecipeManifest> {
        self.recipes.get(self.selected_recipe).cloned()
    }

    fn create_plan(&mut self) {
        self.error = None;
        self.notice = None;
        let Some(recipe) = self.selected_recipe() else {
            self.error = Some("Le catalogue ne contient aucune recette.".to_owned());
            return;
        };
        match planner::build_plan(&recipe, &self.project_title, &self.brief, &self.input_values) {
            Ok(plan) => match Database::open().and_then(|mut database| database.save_plan(&plan)) {
                Ok(()) => {
                    self.notice = Some("Le plan a été enregistré sur cet ordinateur.".to_owned());
                    self.current_plan = Some(plan);
                    self.review_notes.clear();
                }
                Err(error) => self.error = Some(error),
            },
            Err(error) => self.error = Some(error),
        }
    }

    fn start_checks(&mut self) {
        self.error = None;
        self.notice = None;
        let Some(plan) = self.current_plan.clone() else {
            self.error = Some("Construis ou ouvre un plan avant de lancer les contrôles.".to_owned());
            return;
        };
        if !plan.tasks.iter().any(|task| task.local_operation.is_some()) {
            self.notice = Some("Cette recette ne contient pas encore d’opération locale automatisée.".to_owned());
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.worker_rx = Some(receiver);
        self.worker_active = true;
        self.notice = Some("Les contrôles locaux en lecture seule sont en cours…".to_owned());
        std::thread::spawn(move || {
            let result = worker::execute_local_checks(plan);
            let _ = sender.send(result);
        });
    }

    fn poll_worker(&mut self) {
        let Some(receiver) = self.worker_rx.take() else { return; };
        match receiver.try_recv() {
            Ok(Ok(plan)) => {
                let failed = plan.status == "checks_failed";
                self.current_plan = Some(plan);
                self.worker_active = false;
                self.notice = Some(if failed {
                    "Les contrôles sont terminés avec au moins une étape en échec; consulte le détail sous chaque tâche.".to_owned()
                } else {
                    "Les contrôles locaux sont terminés. Les étapes nécessitant un agent restent en attente.".to_owned()
                });
            }
            Ok(Err(error)) => {
                self.worker_active = false;
                self.error = Some(error);
            }
            Err(TryRecvError::Empty) => self.worker_rx = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.worker_active = false;
                self.error = Some("Le worker s’est arrêté avant de transmettre son état.".to_owned());
            }
        }
    }

    fn refresh_history(&mut self) {
        self.error = None;
        match Database::open().and_then(|database| database.recent_runs()) {
            Ok(history) => self.history = history,
            Err(error) => self.error = Some(error),
        }
    }

    fn decide_review(&mut self, task_id: &str, approved: bool) {
        let Some(run_id) = self.current_plan.as_ref().map(|plan| plan.run_id.clone()) else { return; };
        let note = self.review_notes.get(task_id).cloned().unwrap_or_default();
        match Database::open().and_then(|mut database| database.decide_human_review(&run_id, task_id, approved, &note)) {
            Ok(plan) => {
                self.current_plan = Some(plan);
                self.notice = Some(if approved {
                    "Plan approuvé et décision enregistrée. Aucun montage n’a été exécuté.".to_owned()
                } else {
                    "Cette version est refusée et le plan est bloqué. La note a été enregistrée.".to_owned()
                });
                self.error = None;
                self.refresh_history();
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn open_run(&mut self, run_id: &str) {
        match Database::open().and_then(|database| database.load_plan(run_id)) {
            Ok(plan) => {
                self.project_title = plan.project_title.clone();
                self.brief = plan.brief.clone();
                if let Some(index) = self.recipes.iter().position(|recipe| recipe.id == plan.recipe_id) {
                    self.selected_recipe = index;
                }
                self.input_values = plan.inputs.clone();
                self.review_notes.clear();
                self.current_plan = Some(plan);
                self.screen = Screen::Production;
                self.error = None;
                self.notice = Some("Plan chargé depuis l’historique.".to_owned());
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn reload_current_run(&mut self, run_id: &str) {
        match Database::open().and_then(|database| database.load_plan(run_id)) {
            Ok(plan) => {
                self.current_plan = Some(plan);
                self.error = None;
                self.notice = Some("Plan rechargé depuis la base locale.".to_owned());
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("navigation").exact_width(236.0).resizable(false).show(ctx, |ui| {
            ui.add_space(12.0);
            ui.heading("TRACK CONTENT");
            ui.label("Prototype natif");
            ui.add_space(24.0);
            if ui.selectable_label(self.screen == Screen::Production, "Nouvelle production").clicked() {
                self.screen = Screen::Production;
            }
            if ui.selectable_label(self.screen == Screen::History, "Plans enregistrés").clicked() {
                self.screen = Screen::History;
                self.refresh_history();
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                ui.small("Rust · eframe/egui · SQLite");
            });
        });
    }

    fn production_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Préparer une production");
        ui.label("Choisis un profil éditorial et ses règles de ressources avant de construire le plan.");
        ui.add_space(16.0);
        let choices: Vec<(usize, String)> = self.recipes.iter().enumerate().map(|(index, recipe)| (index, recipe.title.clone())).collect();
        let selected_label = choices.iter().find(|(index, _)| *index == self.selected_recipe).map(|(_, title)| title.as_str()).unwrap_or("Aucune recette");
        egui::ComboBox::from_label("Profil de production").selected_text(selected_label).show_ui(ui, |ui| {
            for (index, title) in choices {
                if ui.selectable_value(&mut self.selected_recipe, index, title).changed() {
                    self.current_plan = None;
                    self.error = None;
                }
            }
        });
        let Some(recipe) = self.selected_recipe() else {
            ui.colored_label(egui::Color32::LIGHT_RED, "Le catalogue de recettes est indisponible.");
            return;
        };
        ui.add_space(8.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new(&recipe.content_family).strong());
            ui.label(format!("Approche : {}", recipe.production_approach));
            ui.label(format!("Règle des ressources : {}", recipe.media_mode));
            ui.label(&recipe.summary);
        });
        ui.add_space(16.0);
        ui.label(egui::RichText::new("Projet").strong());
        ui.add(egui::TextEdit::singleline(&mut self.project_title).hint_text("Titre du projet"));
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Résultat attendu").strong());
        ui.add(egui::TextEdit::multiline(&mut self.brief).desired_rows(4).hint_text("Décris ce que le public doit apprendre, comprendre ou voir."));

        if !recipe.inputs.is_empty() {
            ui.add_space(16.0);
            ui.label(egui::RichText::new("Sources nécessaires").strong());
            for input in &recipe.inputs {
                ui.add_space(5.0);
                let value = self.input_values.entry(input.id.clone()).or_default();
                ui.horizontal(|ui| {
                    let requirement = if input.required { "À fournir" } else if input.agent_can_create { "Facultative · l’agent peut la créer" } else { "Facultative" };
                    ui.label(requirement);
                    ui.vertical(|ui| {
                        ui.label(&input.label);
                        match input.kind {
                            crate::domain::InputKind::Text => {
                                ui.add(egui::TextEdit::multiline(value).desired_rows(3).desired_width(ui.available_width()).hint_text("Notes complémentaires"));
                            }
                            _ => {
                                ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()).hint_text("Chemin complet du fichier ou du dossier"));
                            }
                        }
                        ui.small(&input.description);
                    });
                });
            }
        } else {
            ui.add_space(16.0);
            ui.label("Aucun média source n’est requis pour préparer cette recette.");
        }
        ui.add_space(14.0);
        if ui.button("Construire et enregistrer le plan").clicked() { self.create_plan(); }
        if let Some(error) = &self.error {
            ui.add_space(8.0);
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        if let Some(notice) = &self.notice {
            ui.add_space(8.0);
            ui.colored_label(egui::Color32::LIGHT_GREEN, notice);
        }
        if let Some(plan) = self.current_plan.clone() {
            ui.add_space(20.0);
            self.show_plan(ui, &plan);
        }
    }

    fn show_plan(&mut self, ui: &mut egui::Ui, plan: &RunPlan) {
        ui.separator();
        ui.heading("Plan de production");
        ui.horizontal(|ui| {
            ui.label(format!("{} · recette v{}", plan.recipe_id, plan.recipe_version));
            ui.label("·");
            ui.label(&plan.production_approach);
            ui.label("·");
            ui.label(plan.media_mode.to_string());
            ui.label("·");
            ui.label(format!("{} tâches", plan.tasks.len()));
        });
        ui.horizontal(|ui| {
            ui.label(format!("État : {}", plan.status));
            if ui.button("Recharger le plan").clicked() { self.reload_current_run(&plan.run_id); }
            let has_local = plan.tasks.iter().any(|task| task.local_operation.is_some());
            if ui.add_enabled(has_local && !self.worker_active, egui::Button::new(if self.worker_active { "Contrôles en cours…" } else { "Exécuter / reprendre les contrôles locaux" })).clicked() {
                self.start_checks();
            }
            if ui.button("Copier le plan JSON").clicked() {
                match serde_json::to_string_pretty(plan) {
                    Ok(json) => ui.ctx().copy_text(json),
                    Err(error) => self.error = Some(format!("Impossible de sérialiser le plan : {error}")),
                }
            }
        });
        egui::Grid::new("planned-tasks").striped(true).num_columns(7).show(ui, |ui| {
            ui.strong("Ordre"); ui.strong("Étape"); ui.strong("Traitement"); ui.strong("État"); ui.strong("Verrous"); ui.strong("Budget déclaré"); ui.strong("Durée"); ui.end_row();
            for task in &plan.tasks {
                ui.label(task.sequence.to_string());
                ui.vertical(|ui| {
                    ui.label(&task.title);
                    ui.small(&task.id);
                    if let Some(operation) = task.local_operation { ui.small(operation.to_string()); }
                    if task.result.is_some() { ui.small("Résultat enregistré — détails disponibles ci-dessous"); }
                    if let Some(error) = &task.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
                });
                ui.label(task.executor.to_string());
                ui.label(&task.status);
                ui.label(if task.resource_locks.is_empty() { "—".to_owned() } else { task.resource_locks.join(", ") });
                ui.label(task.resource_estimate.as_ref()
                    .map(|estimate| format!("{} Mio · {} thread(s)", estimate.memory_mib, estimate.cpu_threads))
                    .unwrap_or_else(|| "—".to_owned()));
                ui.label(task.duration_ms.map(format_duration).unwrap_or_else(|| "—".to_owned()));
                ui.end_row();
            }
        });
        let measured_operations: Vec<u64> = plan.tasks.iter()
            .filter(|task| task.local_operation.is_some())
            .filter_map(|task| task.duration_ms)
            .collect();
        if !measured_operations.is_empty() {
            let total_ms = measured_operations.iter().copied().sum::<u64>();
            ui.small(format!(
                "Durée cumulée des opérations locales mesurées : {} sur {} étape(s).",
                format_duration(total_ms), measured_operations.len()
            ));
        }
        if plan.tasks.iter().any(|task| task.resource_estimate.is_some()) {
            ui.small("Les budgets RAM/CPU sont des estimations d’admission provisoires, pas des pics mesurés.");
        }
        for task in plan.tasks.iter().filter(|task| task.result.is_some()) {
            if let Some(result) = &task.result {
                egui::CollapsingHeader::new(format!("Résultat enregistré — {}", task.title))
                    .id_salt(("agent-result", &plan.run_id, &task.id))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("Copier le résultat").clicked() { ui.ctx().copy_text(result.clone()); }
                        });
                        ui.add(egui::TextEdit::multiline(&mut result.as_str())
                            .desired_rows(8)
                            .desired_width(ui.available_width())
                            .interactive(false));
                    });
            }
        }
        for task in plan.tasks.iter().filter(|task| task.executor == crate::domain::ExecutorKind::HumanReview && task.status == "awaiting_review") {
            let dependencies_ready = task.depends_on.iter().all(|dependency| {
                plan.tasks.iter().any(|candidate| candidate.id == *dependency && candidate.status == "completed")
            });
            if !dependencies_ready { continue; }
            ui.add_space(10.0);
            ui.group(|ui| {
                ui.heading("Revue humaine requise");
                ui.label("Lis les résultats agent ci-dessus, puis décide si ce plan peut être conservé pour la suite.");
                let note = self.review_notes.entry(task.id.clone()).or_default();
                ui.add(egui::TextEdit::multiline(note)
                    .desired_rows(3)
                    .desired_width(ui.available_width())
                    .hint_text("Note facultative si tu approuves; obligatoire si tu refuses."));
                ui.horizontal(|ui| {
                    if ui.button("Approuver le plan").clicked() { self.decide_review(&task.id, true); }
                    if ui.button("Refuser cette version").clicked() { self.decide_review(&task.id, false); }
                });
            });
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
        if let Some(notice) = &self.notice { ui.colored_label(egui::Color32::LIGHT_GREEN, notice); }
        ui.small(format!("Identifiant : {}", plan.run_id));
    }

    fn history_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Plans enregistrés sur cet ordinateur");
        ui.label("Les plans sont conservés localement. Aucun média n’est copié dans SQLite.");
        ui.add_space(12.0);
        if self.history.is_empty() {
            ui.label("Aucun plan enregistré pour le moment.");
        } else {
            let mut open_id = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for run in &self.history {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&run.project_title);
                            ui.label(format!("{} · v{}", run.recipe_id, run.recipe_version));
                            ui.label(&run.status);
                            if ui.button("Ouvrir").clicked() { open_id = Some(run.run_id.clone()); }
                        });
                        ui.small(&run.run_id);
                    });
                    ui.add_space(6.0);
                }
            });
            if let Some(run_id) = open_id { self.open_run(&run_id); }
        }
        if let Some(error) = &self.error { ui.colored_label(egui::Color32::LIGHT_RED, error); }
    }
}

fn format_duration(duration_ms: u64) -> String {
    if duration_ms < 1_000 {
        format!("{duration_ms} ms")
    } else {
        format!("{:.2} s", duration_ms as f64 / 1_000.0)
    }
}

impl eframe::App for TrackContentApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if self.worker_active { ctx.request_repaint_after(std::time::Duration::from_millis(200)); }
        self.sidebar(ctx);
        egui::CentralPanel::default().show(ctx, |ui| match self.screen {
            Screen::Production => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.production_screen(ui));
            }
            Screen::History => self.history_screen(ui),
        });
    }
}
