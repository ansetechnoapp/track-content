//! Audacity workflow and script result UI.

use super::{
    BTreeSet, Duration, Instant, Path, Screen, TrackContentApp, Value,
    audacity_approval_matches_variant, audacity_approval_values, egui, json, script_stdout_json,
};

impl TrackContentApp {
    pub(super) fn audacity_active_project_title(&self) -> String {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| project.title.clone())
            .unwrap_or_default()
    }

    pub(super) fn audacity_file_title(project_path: &str) -> String {
        Path::new(project_path)
            .file_stem()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub(super) fn audacity_link_preflight_matches_current(&self) -> bool {
        let title = self.audacity_active_project_title();
        self.audacity
            .link_preflight
            .as_ref()
            .is_some_and(|preflight| {
                preflight.get("projectPath").and_then(Value::as_str)
                    == Some(self.audacity.project_path.as_str())
                    && preflight.get("title").and_then(Value::as_str) == Some(title.as_str())
                    && preflight.get("appVersion").and_then(Value::as_str)
                        == Some(self.audacity.app_version.as_str())
                    && self.audacity.project_info.as_ref().is_none_or(|project| {
                        project.get("fingerprint").and_then(Value::as_str)
                            == preflight.get("fingerprint").and_then(Value::as_str)
                    })
            })
    }

    pub(super) fn audacity_capcut_preflight_matches_current(&self) -> bool {
        let title = self.audacity_active_project_title();
        self.audacity.capcut_preflight.as_ref().is_some_and(|plan| {
            plan.get("runId").and_then(Value::as_str)
                == Some(self.audacity.selected_run_id.as_str())
                && plan.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
                && plan.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
                && plan.get("title").and_then(Value::as_str) == Some(title.as_str())
                && plan.get("variantProfile").and_then(Value::as_str)
                    == Some(self.audacity.variant_profile.as_str())
        })
    }

    fn audacity_selected_run(&self) -> Option<&Value> {
        self.audacity
            .watch_status
            .as_ref()?
            .get("runs")?
            .as_array()?
            .iter()
            .find(|run| {
                run.get("runId").and_then(Value::as_str)
                    == Some(self.audacity.selected_run_id.as_str())
            })
    }

    pub(super) fn audacity_selected_variant_ready(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("variants"))
            .and_then(Value::as_array)
            .is_some_and(|variants| {
                variants.iter().any(|variant| {
                    variant.get("profile").and_then(Value::as_str)
                        == Some(self.audacity.variant_profile.as_str())
                        && variant.get("state").and_then(Value::as_str) == Some("ready")
                })
            })
    }

    pub(super) fn audacity_selected_run_awaits_validation(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("state"))
            .and_then(Value::as_str)
            == Some("awaiting-validation")
    }

    fn audacity_selected_run_approved(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("state"))
            .and_then(Value::as_str)
            == Some("approved")
    }

    pub(super) fn audacity_audio_approval_matches_current(&self) -> bool {
        let (approved_variant, audio_approved) = audacity_approval_values(
            self.audacity_selected_run(),
            &self.audacity.approved_variant_profile,
            self.audacity.audio_approved,
        );
        audacity_approval_matches_variant(
            &self.audacity.variant_profile,
            &approved_variant,
            audio_approved,
            self.audacity_selected_variant_ready(),
        )
    }

    fn audacity_selected_transcription_complete(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("transcription"))
            .and_then(|transcription| transcription.get("wordTimecodesComplete"))
            .and_then(Value::as_bool)
            == Some(true)
    }

    fn adopt_saved_audacity_link(&mut self, link: &Value) {
        let linked_path = link
            .get("projectPath")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let adopt_linked_path = self.audacity.project_path.is_empty();
        if adopt_linked_path {
            self.audacity.project_path = linked_path.to_owned();
        }
        if adopt_linked_path || self.audacity.project_path == linked_path {
            self.audacity.app_version = link
                .get("appVersion")
                .and_then(Value::as_str)
                .unwrap_or("3.7.x")
                .to_owned();
        }
        if self.audacity.selected_track_id.is_empty()
            && (adopt_linked_path || self.audacity.project_path == linked_path)
        {
            self.audacity.selected_track_id = link
                .get("selectedTrackId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
        }
    }

    fn restore_audacity_approval_for_selected_run(&mut self) {
        let run_id = self.audacity.selected_run_id.clone();
        let saved = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id
                    && operation.tool_id == "audio"
                    && operation.status == "completed"
                    && operation.settings.get("scriptId").and_then(Value::as_str)
                        == Some("audacity.run-approve")
                    && operation.inputs.get("runId").and_then(Value::as_str)
                        == Some(run_id.as_str())
                    && operation
                        .inputs
                        .get("audioApproved")
                        .and_then(Value::as_str)
                        == Some("true")
            })
            .max_by_key(|operation| operation.created_at_ms)
            .and_then(|operation| {
                Some((
                    operation
                        .inputs
                        .get("variantProfile")
                        .and_then(Value::as_str)?
                        .to_owned(),
                    operation
                        .inputs
                        .get("transcriptionApproved")
                        .and_then(Value::as_str)
                        == Some("true"),
                ))
            });
        if let Some((variant, transcription_approved)) = saved {
            self.audacity.approved_variant_profile = variant.clone();
            self.audacity.variant_profile = variant;
            self.audacity.audio_approved = true;
            self.audacity.transcription_approved = transcription_approved;
        }
    }

    fn select_audacity_action(&mut self, script_id: &str) {
        if self.shell.module_action_id != script_id {
            self.shell.module_action_id = script_id.to_owned();
            self.scripts.selected_id = script_id.to_owned();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
        self.sync_audacity_script_inputs();
    }

    fn sync_audacity_script_inputs(&mut self) {
        let declared_inputs = self
            .scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str)
                    == Some(self.shell.module_action_id.as_str())
            })
            .and_then(|script| script.get("inputs"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|input| input.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        if declared_inputs.is_empty() {
            return;
        }
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let mut values = vec![
            ("projectId", self.shell.project_id.clone()),
            (
                "projectTitle",
                active_project
                    .map(|project| project.title.clone())
                    .unwrap_or_default(),
            ),
            ("projectPath", self.audacity.project_path.clone()),
            ("appVersion", self.audacity.app_version.clone()),
            (
                "fingerprint",
                self.audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("fingerprint"))
                    .and_then(Value::as_str)
                    .or_else(|| {
                        self.audacity
                            .link_preflight
                            .as_ref()
                            .and_then(|preflight| preflight.get("fingerprint"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or_default()
                    .to_owned(),
            ),
            ("trackId", self.audacity.selected_track_id.clone()),
            (
                "trackName",
                self.audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("tracks"))
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .find(|track| {
                        track.get("trackId").and_then(Value::as_str)
                            == Some(self.audacity.selected_track_id.as_str())
                    })
                    .and_then(|track| track.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ),
            ("runId", self.audacity.selected_run_id.clone()),
            (
                "draftId",
                active_project
                    .and_then(|project| project.draft_id.clone())
                    .unwrap_or_default(),
            ),
            ("variantProfile", self.audacity.variant_profile.clone()),
            ("audioApproved", self.audacity.audio_approved.to_string()),
            (
                "transcriptionApproved",
                self.audacity.transcription_approved.to_string(),
            ),
            (
                "replaceExisting",
                self.audacity.replace_existing.to_string(),
            ),
            (
                "expectedCurrentFingerprint",
                self.audacity
                    .link_status
                    .as_ref()
                    .and_then(|status| status.pointer("/link/fingerprint"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ),
        ];
        self.scripts
            .inputs
            .retain(|id, _| declared_inputs.contains(id));
        for (id, value) in values.drain(..) {
            if declared_inputs.contains(id) {
                self.scripts.inputs.insert(id.to_owned(), value);
            }
        }
    }

    fn sync_audacity_workflow_from_script_run(&mut self) {
        let Some(run) = self.scripts.run.clone() else {
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("audacity.")
            || run.get("projectId").and_then(Value::as_str) != Some(self.shell.project_id.as_str())
        {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let updated_at = run
            .get("completedAt")
            .or_else(|| run.get("updatedAt"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let signature = format!("{run_id}|{status}|{updated_at}");
        if signature == self.audacity.last_workflow_run_signature {
            return;
        }
        self.audacity.last_workflow_run_signature = signature;
        if status != "completed" {
            return;
        }
        let Some(output) = script_stdout_json(&run) else {
            return;
        };
        match script_id {
            "audacity.project-info" => {
                self.audacity.project_info = output.get("project").cloned();
                self.audacity.link_preflight = None;
                self.audacity.capcut_preflight = None;
                let tracks = self
                    .audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("tracks"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !tracks.iter().any(|track| {
                    track.get("trackId").and_then(Value::as_str)
                        == Some(self.audacity.selected_track_id.as_str())
                }) {
                    self.audacity.selected_track_id = tracks
                        .first()
                        .and_then(|track| track.get("trackId"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                }
            }
            "audacity.link-preflight" => {
                self.audacity.link_preflight = output.get("preflight").cloned();
                self.audacity.capcut_preflight = None;
            }
            "audacity.link-status" => {
                self.audacity.link_status = Some(output.clone());
                if let Some(link) = output.get("link").filter(|link| !link.is_null()) {
                    self.adopt_saved_audacity_link(link);
                }
            }
            "audacity.link-save" => {
                self.audacity.link_status = Some(json!({
                    "format": "track-content-audacity-link-status-v1",
                    "projectId": output.get("projectId"),
                    "projectTitle": output.get("projectTitle"),
                    "link": output.get("link"),
                }));
                self.audacity.link_preflight = None;
                self.audacity.watch_status = None;
                self.audacity.next_watch_poll = Instant::now();
            }
            "audacity.watch-status" => {
                self.audacity.watch_status = Some(output.clone());
                if let Some(link) = output.get("link").filter(|link| !link.is_null()) {
                    self.audacity.link_status = Some(json!({
                        "format": "track-content-audacity-link-status-v1",
                        "projectId": output.get("projectId"),
                        "projectTitle": output.get("projectTitle"),
                        "link": link,
                    }));
                    self.adopt_saved_audacity_link(link);
                }
                let runs = output
                    .get("runs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !runs.iter().any(|item| {
                    item.get("runId").and_then(Value::as_str)
                        == Some(self.audacity.selected_run_id.as_str())
                }) {
                    let previous_run = self.audacity.selected_run_id.clone();
                    self.audacity.selected_run_id = runs
                        .first()
                        .and_then(|item| item.get("runId"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if self.audacity.selected_run_id != previous_run {
                        self.audacity.run_files_result = None;
                        self.audacity.variant_profile.clear();
                        self.audacity.approved_variant_profile.clear();
                        self.audacity.audio_approved = false;
                        self.audacity.transcription_approved = false;
                        self.audacity.capcut_preflight = None;
                        self.restore_audacity_approval_for_selected_run();
                    }
                }
                self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(5);
            }
            "audacity.run-files" => {
                self.audacity.run_files_result = Some(output.clone());
                self.audacity.selected_run_id = output
                    .get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
            }
            "audacity.run-approve" => {
                self.audacity.approved_variant_profile = self.audacity.variant_profile.clone();
                self.audacity.capcut_preflight = None;
                self.audacity.next_watch_poll = Instant::now();
            }
            "audacity.capcut-preflight" => {
                self.audacity.capcut_preflight = output.get("plan").cloned();
            }
            "audacity.capcut-apply" => {
                self.audacity.capcut_preflight = None;
                self.audacity.next_watch_poll = Instant::now();
            }
            "audacity.watch-start" | "audacity.watch-stop" => {
                let mut status = self
                    .audacity
                    .watch_status
                    .clone()
                    .unwrap_or_else(|| json!({"runs": []}));
                if let Some(object) = status.as_object_mut() {
                    object.insert(
                        "serviceRunning".to_owned(),
                        output
                            .get("serviceRunning")
                            .cloned()
                            .unwrap_or(Value::Bool(false)),
                    );
                    object.insert(
                        "watcher".to_owned(),
                        output.get("watcher").cloned().unwrap_or(Value::Null),
                    );
                }
                self.audacity.watch_status = Some(status);
                self.audacity.next_watch_poll = Instant::now();
            }
            _ => {}
        }
        self.sync_audacity_script_inputs();
    }

    fn request_audacity_watch_poll(&mut self) {
        if self.audacity.watch_poll_plan_pending.is_some()
            || self.scripts.bridge.is_none()
            || self.scripts.plan.is_some()
            || self.scripts.pending_approval.is_some()
            || self.scripts.run.as_ref().is_some_and(|run| {
                matches!(
                    run.get("status").and_then(Value::as_str),
                    Some("queued" | "running")
                )
            })
        {
            self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(1);
            return;
        }
        let project_title = self.audacity_active_project_title();
        if self.shell.project_id.trim().is_empty() || project_title.is_empty() {
            return;
        }
        let inputs = json!({
            "projectId": self.shell.project_id,
            "projectTitle": project_title,
        });
        self.audacity.watch_poll_plan_pending = Some(json!({
            "projectId": self.shell.project_id,
            "inputs": inputs,
        }));
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": "audacity.watch-status", "inputs": inputs }),
        );
        self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(5);
    }

    pub(super) fn finish_audacity_watch_poll_plan(&mut self, result: &Value) {
        let Some(pending) = self.audacity.watch_poll_plan_pending.take() else {
            return;
        };
        let pending_project = pending
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let inputs = pending.get("inputs").cloned().unwrap_or(Value::Null);
        let plan_matches = result.pointer("/script/id").and_then(Value::as_str)
            == Some("audacity.watch-status")
            && result.get("resolved_inputs") == Some(&inputs)
            && pending_project == self.shell.project_id;
        if !plan_matches {
            self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(5);
            return;
        }
        self.scripts.plan = None;
        self.send_script_request(
            "module-action.run",
            "run",
            json!({
                "script_id": "audacity.watch-status",
                "project_id": pending_project,
                "inputs": inputs,
            }),
        );
    }

    pub(super) fn audacity_module_screen(&mut self, ui: &mut egui::Ui) {
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request(
                "scripts.history",
                "runs",
                json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}),
            );
        }
        if self.audacity.loaded_project_id != self.shell.project_id {
            self.audacity.loaded_project_id = self.shell.project_id.clone();
            self.audacity.project_path.clear();
            self.audacity.project_info = None;
            self.audacity.link_preflight = None;
            self.audacity.link_status = None;
            self.audacity.watch_status = None;
            self.audacity.run_files_result = None;
            self.audacity.capcut_preflight = None;
            self.audacity.selected_track_id.clear();
            self.audacity.selected_run_id.clear();
            self.audacity.variant_profile.clear();
            self.audacity.approved_variant_profile.clear();
            self.audacity.audio_approved = false;
            self.audacity.transcription_approved = false;
            self.audacity.replace_existing = false;
            self.audacity.watch_poll_plan_pending = None;
            self.audacity.last_workflow_run_signature.clear();
            self.audacity.next_watch_poll = Instant::now();
            self.refresh_operations();
            if self.shell.module_action_id.starts_with("audacity.") {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
            }
        }
        self.sync_audacity_workflow_from_script_run();

        let mut choose_project_file = false;
        let mut action_to_select: Option<String> = None;
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let active_title = active_project
            .as_ref()
            .map(|project| project.title.clone())
            .unwrap_or_default();
        let capcut_target_ready = active_project.as_ref().is_some_and(|project| {
            !self.shell.draft_id.is_empty()
                && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        let file_exists = Path::new(&self.audacity.project_path).is_file()
            && Path::new(&self.audacity.project_path)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("aup3"));
        let audacity_title = Self::audacity_file_title(&self.audacity.project_path);
        let exact_audacity_title = !audacity_title.is_empty() && audacity_title == active_title;

        ui.heading("Audio · Audacity");
        ui.label("Parcours guidé de la prise Audacity vers une nouvelle piste CapCut, avec états et identifiants repris automatiquement.");
        ui.small("Toutes les commandes restent allowlistées; chaque écriture conserve son précontrôle et son approbation Desktop.");
        ui.add_space(8.0);
        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
            ui.label(egui::RichText::new("Projet Desktop actif").strong());
            if let Some(project) = &active_project {
                ui.label(format!("{} · projectId {}", project.title, project.project_id));
                ui.label(format!("draftId CapCut : {}", project.draft_id.as_deref().unwrap_or("aucune liaison")));
                if project.capcut_title.as_deref() != Some(project.title.as_str()) {
                    ui.colored_label(crate::ui_theme::warning(ui), "Le titre CapCut doit être exactement identique au titre du projet Desktop avant toute écriture.");
                }
            } else {
                ui.colored_label(crate::ui_theme::warning(ui), "Sélectionne un projet Desktop avant de lier Audacity.");
            }
            if ui.button("Choisir le projet Desktop…").clicked() {
                self.shell.screen = Screen::Projects;
            }
            });

            columns[1].add_space(8.0);
            crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
            ui.label(egui::RichText::new("1 · Projet Audacity et piste").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Choisir un fichier .aup3…").clicked() {
                    choose_project_file = true;
                }
                if ui.button("Contrôler Audacity").clicked() {
                    action_to_select = Some("audacity.health".to_owned());
                }
                if ui.button("Relire la liaison").clicked() {
                    action_to_select = Some("audacity.link-status".to_owned());
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Version de l’adaptateur");
                egui::ComboBox::from_id_salt("audacity-app-version")
                    .selected_text(&self.audacity.app_version)
                    .show_ui(ui, |ui| {
                        if ui.selectable_value(&mut self.audacity.app_version, "3.7.x".to_owned(), "3.7.x").changed()
                            || ui.selectable_value(&mut self.audacity.app_version, "4.x".to_owned(), "4.x").changed()
                        {
                            self.audacity.project_info = None;
                            self.audacity.link_preflight = None;
                            self.audacity.selected_track_id.clear();
                            self.audacity.capcut_preflight = None;
                            self.scripts.plan = None;
                        }
                    });
            });
            if self.audacity.project_path.is_empty() {
                ui.small("Choisis le .aup3 exact à surveiller. Le fichier ne sera ni déplacé ni renommé.");
            } else {
                ui.monospace(&self.audacity.project_path);
                if !file_exists {
                    ui.colored_label(crate::ui_theme::error(ui), "Le fichier doit exister localement et porter l’extension .aup3.");
                } else if !exact_audacity_title {
                    ui.colored_label(crate::ui_theme::warning(ui), format!("Liaison bloquée : le nom Audacity « {audacity_title} » doit être exactement « {active_title} ». Renomme le projet explicitement ou choisis le bon fichier."));
                } else {
                    ui.small(format!("Titre exact confirmé : {audacity_title}"));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(file_exists && exact_audacity_title, egui::Button::new("Lire les pistes et l’empreinte"))
                    .clicked() {
                    action_to_select = Some("audacity.project-info".to_owned());
                }
                if ui.add_enabled(file_exists && exact_audacity_title, egui::Button::new("Précontrôler le lien"))
                    .clicked() {
                    action_to_select = Some("audacity.link-preflight".to_owned());
                }
            });
            if let Some(project_info) = &self.audacity.project_info {
                let tracks = project_info
                    .get("tracks")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                ui.separator();
                ui.label(format!("{} piste(s) audio trouvée(s) · empreinte {}", tracks.len(), project_info.get("fingerprint").and_then(Value::as_str).unwrap_or("indisponible")));
                if tracks.is_empty() {
                    ui.colored_label(crate::ui_theme::warning(ui), "Aucune piste audio sélectionnable n’a été renvoyée par Audacity.");
                } else {
                    let selected_track = tracks.iter().find(|track| {
                        track.get("trackId").and_then(Value::as_str)
                            == Some(self.audacity.selected_track_id.as_str())
                    });
                    let selected_text = selected_track
                        .and_then(|track| track.get("name"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| "Choisir une piste…".to_owned());
                    egui::ComboBox::from_id_salt("audacity-track-selection")
                        .selected_text(selected_text)
                        .show_ui(ui, |ui| {
                            for track in &tracks {
                                let id = track.get("trackId").and_then(Value::as_str).unwrap_or_default();
                                let name = track.get("name").and_then(Value::as_str).unwrap_or("Piste sans nom");
                                let start = track.get("startSeconds").and_then(Value::as_f64).unwrap_or(0.0);
                                let end = track.get("endSeconds").and_then(Value::as_f64).unwrap_or(0.0);
                                ui.selectable_value(&mut self.audacity.selected_track_id, id.to_owned(), format!("{name} · {}–{} s", start.round() as u64, end.round() as u64));
                            }
                        });
                    if self.audacity_link_preflight_matches_current() {
                        ui.small("Précontrôle du fichier prêt. La liaison revalide le fichier, l’empreinte, la piste et le titre avant sauvegarde.");
                    }
                    ui.checkbox(&mut self.audacity.replace_existing, "Remplacer une liaison Audacity existante");
                    if self.audacity.replace_existing {
                        let current_fingerprint = self.audacity.link_status
                            .as_ref()
                            .and_then(|status| status.pointer("/link/fingerprint"))
                            .and_then(Value::as_str)
                            .unwrap_or("aucune liaison chargée");
                        ui.small(format!("Empreinte attendue pour le remplacement : {current_fingerprint}"));
                    }
                    if ui.add_enabled(
                        file_exists && exact_audacity_title && !self.audacity.selected_track_id.is_empty()
                            && self.audacity_link_preflight_matches_current(),
                        egui::Button::new("Lier ce projet et cette piste…"),
                    ).clicked() {
                        action_to_select = Some("audacity.link-save".to_owned());
                    }
                }
            }
            if let Some(link) = self.audacity.link_status.as_ref().and_then(|status| status.get("link")).filter(|link| !link.is_null()) {
                ui.separator();
                ui.label(egui::RichText::new("Liaison enregistrée").strong());
                ui.small(format!("{} · piste {} · draftId {}", link.get("projectPath").and_then(Value::as_str).unwrap_or("chemin absent"), link.get("selectedTrackName").and_then(Value::as_str).unwrap_or("piste inconnue"), link.get("draftId").and_then(Value::as_str).unwrap_or("aucun")));
            }
            });
        });

        ui.add_space(8.0);
        ui.columns(2, |columns| {
            crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
            ui.label(egui::RichText::new("2 · Surveillance et prises").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Actualiser l’état et les prises").clicked() {
                    action_to_select = Some("audacity.watch-status".to_owned());
                }
                if ui
                    .add_enabled(
                        self.audacity
                            .link_status
                            .as_ref()
                            .and_then(|status| status.get("link"))
                            .is_some_and(|link| !link.is_null()),
                        egui::Button::new("Démarrer la surveillance…"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.watch-start".to_owned());
                }
                if ui.button("Arrêter la surveillance…").clicked() {
                    action_to_select = Some("audacity.watch-stop".to_owned());
                }
            });
            if let Some(status) = &self.audacity.watch_status {
                let watcher = status.get("watcher").filter(|watcher| !watcher.is_null());
                if let Some(watcher) = watcher {
                    ui.label(format!(
                        "Watcher : {} · état {} · dernière prise {}",
                        if watcher
                            .get("watcherEnabled")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                        {
                            "actif"
                        } else {
                            "arrêté"
                        },
                        watcher
                            .get("state")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnu"),
                        watcher
                            .get("lastRunId")
                            .and_then(Value::as_str)
                            .unwrap_or("aucune")
                    ));
                    if let Some(error) = watcher
                        .get("lastError")
                        .and_then(Value::as_str)
                        .filter(|error| !error.is_empty())
                    {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                } else {
                    ui.small(
                        "Aucun watcher persistant n’est encore configuré pour le projet actif.",
                    );
                }
                let watcher_enabled = watcher.is_some_and(|item| {
                    item.get("watcherEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                });
                let service_running = status
                    .get("serviceRunning")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let runs = status
                    .get("runs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !runs.is_empty() {
                    let selected_run = runs.iter().find(|run| {
                        run.get("runId").and_then(Value::as_str)
                            == Some(self.audacity.selected_run_id.as_str())
                    });
                    let selected_label = selected_run
                        .map(|run| {
                            format!(
                                "{} · {} · {}",
                                run.get("selectedTrackName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("piste"),
                                run.get("state")
                                    .and_then(Value::as_str)
                                    .unwrap_or("état inconnu"),
                                run.get("startedAt")
                                    .and_then(Value::as_str)
                                    .unwrap_or("date inconnue")
                            )
                        })
                        .unwrap_or_else(|| "Choisir une prise…".to_owned());
                    let mut selected_changed = false;
                    egui::ComboBox::from_id_salt("audacity-run-selection")
                        .selected_text(selected_label)
                        .show_ui(ui, |ui| {
                            for run in &runs {
                                let run_id =
                                    run.get("runId").and_then(Value::as_str).unwrap_or_default();
                                let track = run
                                    .get("selectedTrackName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("piste");
                                let state = run
                                    .get("state")
                                    .and_then(Value::as_str)
                                    .unwrap_or("état inconnu");
                                let started = run
                                    .get("startedAt")
                                    .and_then(Value::as_str)
                                    .unwrap_or("date inconnue");
                                selected_changed |= ui
                                    .selectable_value(
                                        &mut self.audacity.selected_run_id,
                                        run_id.to_owned(),
                                        format!("{track} · {state} · {started}"),
                                    )
                                    .changed();
                            }
                        });
                    if selected_changed {
                        self.audacity.run_files_result = None;
                        self.audacity.variant_profile.clear();
                        self.audacity.approved_variant_profile.clear();
                        self.audacity.audio_approved = false;
                        self.audacity.transcription_approved = false;
                        self.audacity.capcut_preflight = None;
                        self.scripts.plan = None;
                        self.restore_audacity_approval_for_selected_run();
                    }
                    if ui
                        .add_enabled(
                            !self.audacity.selected_run_id.is_empty(),
                            egui::Button::new("Charger les sorties du run"),
                        )
                        .clicked()
                    {
                        action_to_select = Some("audacity.run-files".to_owned());
                    }
                }
                if service_running && watcher_enabled {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.small("Mise à jour automatique de l’état toutes les cinq secondes.");
                    });
                }
            }
            });

            columns[1].add_space(8.0);
            crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
            ui.label(egui::RichText::new("3 · Écoute et décisions").strong());
            let ready_variants = self
                .audacity_selected_run()
                .and_then(|run| run.get("variants"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|variant| {
                    variant.get("state").and_then(Value::as_str) == Some("ready")
                })
                .filter_map(|variant| {
                    variant
                        .get("profile")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .collect::<Vec<_>>();
            let transcription_complete = self.audacity_selected_transcription_complete();
            let previous_variant = self.audacity.variant_profile.clone();
            ui.horizontal_wrapped(|ui| {
                ui.label("Variante à écouter puis choisir");
                egui::ComboBox::from_id_salt("audacity-variant-selection")
                    .selected_text(if ready_variants.contains(&self.audacity.variant_profile) {
                        self.audacity.variant_profile.as_str()
                    } else {
                        "Choisir une variante prête…"
                    })
                    .show_ui(ui, |ui| {
                        for variant in &ready_variants {
                            ui.selectable_value(&mut self.audacity.variant_profile, variant.clone(), variant.as_str());
                        }
                    });
            });
            if ready_variants.is_empty() {
                ui.colored_label(crate::ui_theme::warning(ui), "Aucune variante n’est encore prête pour cette prise.");
            }
            if self.audacity.variant_profile != previous_variant {
                self.audacity.approved_variant_profile.clear();
                self.audacity.audio_approved = false;
                self.audacity.capcut_preflight = None;
                self.scripts.plan = None;
            }
            ui.checkbox(&mut self.audacity.audio_approved, "J’ai écouté et j’approuve l’audio de cette variante");
            if transcription_complete {
                ui.checkbox(&mut self.audacity.transcription_approved, "J’approuve séparément la transcription complète");
            } else {
                self.audacity.transcription_approved = false;
                ui.add_enabled(false, egui::Checkbox::new(&mut self.audacity.transcription_approved, "Transcription incomplète : pas d’approbation de texte possible"));
            }
            if self.audacity_selected_run_approved()
                && self.audacity.approved_variant_profile.is_empty()
                && self.audacity.audio_approved
            {
                ui.colored_label(crate::ui_theme::warning(ui), "Ce run est déjà approuvé, mais Desktop ne retrouve pas la variante de cette décision. Le préflight est bloqué tant que cette information n’est pas disponible.");
            } else if !self.audacity.approved_variant_profile.is_empty()
                && self.audacity.approved_variant_profile == self.audacity.variant_profile
            {
                ui.small("Approbation précédente retrouvée dans Opérations et résultats pour cette prise et cette variante.");
            }
            ui.small("L’approbation transcription n’est transmise que si elle est cochée; l’action conserve en plus la confirmation Desktop avant écriture.");
            if ui.add_enabled(
                !self.audacity.selected_run_id.is_empty()
                    && self.audacity.audio_approved
                    && ready_variants.contains(&self.audacity.variant_profile)
                    && self.audacity_selected_run_awaits_validation(),
                egui::Button::new("Enregistrer ces décisions…"),
            ).clicked() {
                action_to_select = Some("audacity.run-approve".to_owned());
            }
            if self.audacity.run_files_result.is_some() {
                ui.small("Les sorties du run restent disponibles ci-dessous, avec écoute séquentielle et comparaison A/B.");
            }
            });
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("4 · Ajouter à CapCut").strong());
            if !capcut_target_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "Préflight bloqué tant que le projet actif n’a pas de draftId CapCut lié et un titre strictement identique.");
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        capcut_target_ready
                            && !self.audacity.selected_run_id.is_empty()
                            && self.audacity_audio_approval_matches_current(),
                        egui::Button::new("Précontrôler l’ajout CapCut"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.capcut-preflight".to_owned());
                }
                if ui
                    .add_enabled(
                        capcut_target_ready
                            && !self.audacity.selected_run_id.is_empty()
                            && self.audacity_audio_approval_matches_current()
                            && self.audacity_capcut_preflight_matches_current(),
                        egui::Button::new("Ajouter à la fin de la timeline…"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.capcut-apply".to_owned());
                }
            });
            if let Some(plan) = &self.audacity.capcut_preflight {
                ui.monospace(serde_json::to_string_pretty(plan).unwrap_or_default());
                ui.small("L’application refait le préflight, écrit uniquement en ajout à la fin, sauvegarde et restaure en cas d’erreur.");
            }
        });

        if let Some(action) = action_to_select {
            self.select_audacity_action(&action);
        }
        if choose_project_file {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Choisir un projet Audacity .aup3")
                .add_filter("Projet Audacity", &["aup3"])
                .pick_file()
            {
                if path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("aup3"))
                {
                    self.audacity.project_path = path.display().to_string();
                    self.audacity.project_info = None;
                    self.audacity.link_preflight = None;
                    self.audacity.selected_track_id.clear();
                    self.audacity.capcut_preflight = None;
                    self.scripts.plan = None;
                    self.sync_audacity_script_inputs();
                } else {
                    self.shell.error =
                        Some("Le fichier choisi doit être un projet .aup3 existant.".to_owned());
                }
            }
        }

        if self.audacity.watch_status.as_ref().is_some_and(|status| {
            status
                .get("serviceRunning")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && status
                    .pointer("/watcher/watcherEnabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
        }) {
            if Instant::now() >= self.audacity.next_watch_poll {
                self.request_audacity_watch_poll();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }

        if self.shell.module_action_id.starts_with("audacity.") {
            self.sync_audacity_script_inputs();
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Action guidée sélectionnée").strong());
                self.render_module_action_form(ui, "audio");
            });
        }

        let action_ids = crate::tool_catalog::available_script_ids("audio").to_vec();
        egui::CollapsingHeader::new(format!("Toutes les actions allowlistées · {}", action_ids.len()))
            .id_salt("audacity-all-actions")
            .show(ui, |ui| {
                ui.small("Les treize actions restent disponibles ici. Les paramètres d’identité sont repris du parcours guidé; les deux approbations et l’approbation Desktop restent distinctes.");
                ui.horizontal_wrapped(|ui| {
                    for script_id in action_ids {
                        let title = self.scripts.catalog.iter()
                            .find(|script| script.get("id").and_then(Value::as_str) == Some(script_id))
                            .and_then(|script| script.get("name").and_then(Value::as_str))
                            .unwrap_or(script_id);
                        if ui.selectable_label(self.shell.module_action_id == script_id, title).clicked() {
                            self.select_audacity_action(script_id);
                        }
                    }
                });
            });
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }
}
