//! CapCut motion template editing and media UI.

use super::{
    Database, Digest, OperationRecord, PathBuf, Screen, Sha256, TrackContentApp, Value, Write,
    copy_motion_template_asset, egui, json, parse_run_timestamp_ms,
};
use std::sync::{Arc, Mutex};

const MOTION_TEMPLATE_MANIFEST_MAX_BYTES: u64 = 4 * 1024 * 1024;
const MOTION_TEMPLATE_MEDIA_METADATA_MAX_BYTES: u64 = 64 * 1024;
const MOTION_TEMPLATE_MEDIA_MAX_BYTES: u64 = 10 * 1024 * 1024;
const MOTION_TEMPLATE_COMPACT_CONTROLS_WIDTH: f32 = 760.0;
const MOTION_TEMPLATE_COMPACT_EDITOR_WIDTH: f32 = 1040.0;
const MOTION_TEMPLATE_COMPACT_SLOT_WIDTH: f32 = 600.0;

fn read_motion_template_bytes_bounded(
    path: &std::path::Path,
    max_bytes: u64,
    description: &str,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let file = std::fs::File::open(path)
        .map_err(|error| format!("Lecture de {description} impossible : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Métadonnées de {description} indisponibles : {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{description} doit être un fichier ordinaire."));
    }
    if metadata.len() > max_bytes {
        return Err(format!(
            "{description} dépasse la limite de {max_bytes} octets."
        ));
    }

    let initial_capacity = usize::try_from(metadata.len())
        .map_err(|_| format!("Taille de {description} incompatible avec cette plateforme."))?;
    let mut bytes = Vec::with_capacity(initial_capacity);
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let count = reader
            .read(&mut chunk)
            .map_err(|error| format!("Lecture de {description} impossible : {error}"))?;
        if count == 0 {
            break;
        }
        let next_len = bytes
            .len()
            .checked_add(count)
            .ok_or_else(|| format!("Taille de {description} invalide."))?;
        if u64::try_from(next_len).map_or(true, |size| size > max_bytes) {
            return Err(format!(
                "{description} dépasse la limite de {max_bytes} octets."
            ));
        }
        if next_len > bytes.capacity() {
            bytes
                .try_reserve_exact(next_len - bytes.len())
                .map_err(|error| {
                    format!("Allocation bornée de {description} impossible : {error}")
                })?;
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    Ok(bytes)
}

fn read_motion_template_text_bounded(
    path: &std::path::Path,
    max_bytes: u64,
    description: &str,
) -> Result<String, String> {
    let bytes = read_motion_template_bytes_bounded(path, max_bytes, description)?;
    String::from_utf8(bytes)
        .map_err(|error| format!("Le texte de {description} n’est pas un UTF-8 valide : {error}"))
}

struct MotionDraftLoad {
    raw: Option<String>,
    expected_revision: i64,
}

struct MotionDraftSaved {
    raw: String,
    warning: Option<String>,
}

struct MotionTemplateExportSaved {
    saved: crate::motion_templates::SavedOutputs,
    operations: Vec<OperationRecord>,
    artifacts: Vec<super::ArtifactRecord>,
    notice: String,
}

struct MotionTemplateRequestSaved {
    request_id: String,
    request_path: PathBuf,
}

#[derive(Clone)]
struct MotionTemplateMediaImport {
    base_draft: crate::motion_templates::Draft,
    draft: crate::motion_templates::Draft,
    imported_count: usize,
    error: Option<String>,
}

struct MotionTemplateRunSaved {
    operation_id: String,
    failure_reason: Option<String>,
    operations: Vec<OperationRecord>,
    artifacts: Vec<super::ArtifactRecord>,
}

fn merge_motion_template_media_import(
    current: &mut crate::motion_templates::Draft,
    base: &crate::motion_templates::Draft,
    imported: &crate::motion_templates::Draft,
) -> Option<String> {
    let mut conflicts = 0usize;
    for (index, (base_slot, imported_slot)) in base.slots.iter().zip(&imported.slots).enumerate() {
        if same_slot_media(base_slot, imported_slot) {
            continue;
        }
        let Some(current_slot) = current.slots.get_mut(index) else {
            conflicts += 1;
            continue;
        };
        if current_slot.id != base_slot.id
            || current_slot.index != base_slot.index
            || !same_slot_media(current_slot, base_slot)
        {
            conflicts += 1;
            continue;
        }
        current_slot.media_id = imported_slot.media_id.clone();
        current_slot.media_name = imported_slot.media_name.clone();
        current_slot.width = imported_slot.width;
        current_slot.height = imported_slot.height;
        current_slot.aspect_ratio = imported_slot.aspect_ratio;
    }

    if imported.background_video_asset_id != base.background_video_asset_id
        || imported.background_video_name != base.background_video_name
        || imported.background_mode != base.background_mode
    {
        if current.background_video_asset_id == base.background_video_asset_id
            && current.background_video_name == base.background_video_name
            && current.background_mode == base.background_mode
        {
            current.background_video_asset_id = imported.background_video_asset_id.clone();
            current.background_video_name = imported.background_video_name.clone();
            current.background_mode = imported.background_mode.clone();
        } else {
            conflicts += 1;
        }
    }
    if imported.voice_asset_id != base.voice_asset_id || imported.voice_name != base.voice_name {
        if current.voice_asset_id == base.voice_asset_id && current.voice_name == base.voice_name {
            current.voice_asset_id = imported.voice_asset_id.clone();
            current.voice_name = imported.voice_name.clone();
        } else {
            conflicts += 1;
        }
    }
    if current.updated_at == base.updated_at {
        current.updated_at = imported.updated_at.clone();
    }
    (conflicts > 0).then(|| {
        format!(
            "{conflicts} média(s) n’ont pas été appliqués, car les emplacements ont changé pendant l’import. Vérifiez le brouillon puis relancez l’import si nécessaire."
        )
    })
}

fn same_slot_media(
    left: &crate::motion_templates::MediaSlot,
    right: &crate::motion_templates::MediaSlot,
) -> bool {
    left.media_id == right.media_id
        && left.media_name == right.media_name
        && left.width == right.width
        && left.height == right.height
        && left.aspect_ratio == right.aspect_ratio
}

fn save_motion_template_ui_export(
    request: &crate::motion_templates::ExportRequest,
    operation_id: String,
    recipe_export: bool,
) -> Result<crate::motion_templates::SavedOutputs, String> {
    use crate::motion_templates::{SavedOutputs, validate_export_request};

    let (project, _) = validate_export_request(request)?;
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let project_hash = format!("{:x}", Sha256::digest(request.project_id.as_bytes()));
    let result_dir = desktop_root
        .join("artifacts")
        .join("motion-templates")
        .join(&project_hash[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir).map_err(|error| {
        format!("Impossible de préparer les résultats Motion HyperFrames : {error}")
    })?;

    let action = if recipe_export {
        "export-automation-recipe"
    } else {
        "export-template-manifest"
    };
    let (name, bytes, kind, metadata) = if recipe_export {
        let recipe = request.draft.automation_recipe()?;
        let bytes = serde_json::to_vec_pretty(&recipe)
            .map_err(|error| format!("Recette Motion invalide : {error}"))?;
        let name = format!(
            "{}-{}s-automation.json",
            request.draft.template_id, request.draft.duration_seconds
        );
        let metadata = json!({
            "templateId": request.draft.template_id,
            "automationMode": recipe.pointer("/automation/mode"),
            "batchable": recipe.pointer("/automation/batchable"),
            "expectedRevision": request.expected_revision
        });
        (name, bytes, "json", metadata)
    } else {
        let manifest = request.draft.manifest()?;
        let bytes = serde_json::to_vec_pretty(&manifest)
            .map_err(|error| format!("Manifeste Motion invalide : {error}"))?;
        let metadata = json!({
            "templateId": request.draft.template_id,
            "format": request.draft.format,
            "durationSeconds": request.draft.duration_seconds,
            "imageCount": request.draft.slots.len(),
            "expectedRevision": request.expected_revision
        });
        (
            "motion-template-manifest.json".to_owned(),
            bytes,
            "manifest",
            metadata,
        )
    };
    let path = result_dir.join(&name);
    super::capcut_support::write_capcut_file_idempotent(&path, &bytes).map_err(|error| {
        format!(
            "Impossible d’écrire les résultats Motion dans {} : {error}",
            path.display()
        )
    })?;

    let digest = format!("{:x}", Sha256::digest(&bytes));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let artifact_id = if recipe_export {
        format!("{operation_id}-automation")
    } else {
        format!("{operation_id}-manifest")
    };
    let storage_ref = path.display().to_string();
    let artifact = super::ArtifactRecord {
        artifact_id: artifact_id.clone(),
        project_id: request.project_id.clone(),
        tool_id: "motion".to_owned(),
        kind: kind.to_owned(),
        name,
        mime_type: "application/json".to_owned(),
        storage_ref: storage_ref.clone(),
        sha256: digest.clone(),
        prompt: Some(request.draft.automation_text.clone()),
        metadata,
        created_at_ms: now,
        updated_at_ms: now,
    };
    let operation = OperationRecord {
        operation_id: operation_id.clone(),
        project_id: request.project_id.clone(),
        draft_id: project.draft_id.clone(),
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: json!({
            "action": action,
            "templateId": request.draft.template_id,
            "format": request.draft.format,
            "durationSeconds": request.draft.duration_seconds
        }),
        inputs: json!({
            "projectId": request.project_id,
            "expectedRevision": request.expected_revision,
            "imageMode": request.draft.image_mode
        }),
        outputs: json!({
            "artifactId": artifact_id,
            "storageRef": storage_ref,
            "sha256": digest
        }),
        error: None,
        created_at_ms: now,
        started_at_ms: Some(now),
        completed_at_ms: Some(now),
        duration_ms: Some(0),
    };
    let mut database = Database::open().map_err(|error| {
        format!(
            "Le résultat est conservé dans {}, mais SQLite est indisponible : {error}",
            result_dir.display()
        )
    })?;
    if !database.has_operation(&operation_id, &request.project_id, "motion")? {
        database
            .save_operation_and_artifact(&operation, &artifact)
            .map_err(|error| {
                format!(
                    "Le résultat est conservé dans {}, mais son enregistrement SQLite a échoué : {error}",
                    result_dir.display()
                )
            })?;
    }
    Ok(SavedOutputs {
        operation,
        artifact,
        result_dir,
    })
}

fn motion_template_category_combo(
    ui: &mut egui::Ui,
    categories: &[Value],
    category_id: &mut String,
    width: Option<f32>,
) {
    let selected_text = if category_id.is_empty() {
        "Toutes les catégories"
    } else {
        categories
            .iter()
            .find(|category| {
                category.get("id").and_then(Value::as_str) == Some(category_id.as_str())
            })
            .and_then(|category| category.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("Catégorie")
    };
    let mut combo = egui::ComboBox::from_id_salt("motion-template-category");
    if let Some(width) = width {
        combo = combo.width(width);
    }
    combo.selected_text(selected_text).show_ui(ui, |ui| {
        ui.selectable_value(category_id, String::new(), "Toutes les catégories");
        for category in categories {
            let id = category
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let name = category.get("name").and_then(Value::as_str).unwrap_or(id);
            ui.selectable_value(category_id, id.to_owned(), name);
        }
    });
}

fn motion_template_import_buttons(
    ui: &mut egui::Ui,
    import_media: &mut Option<(&'static str, Option<usize>)>,
    compact: bool,
) {
    let import_images = if compact {
        ui.small_button("Importer plusieurs images…")
    } else {
        ui.button("Importer plusieurs images…")
    };
    if import_images.clicked() {
        *import_media = Some(("image", None));
    }
    let import_video = if compact {
        ui.small_button("Vidéo de fond…")
    } else {
        ui.button("Vidéo de fond…")
    };
    if import_video.clicked() {
        *import_media = Some(("video", None));
    }
    let import_audio = if compact {
        ui.small_button("Audio / narration…")
    } else {
        ui.button("Audio / narration…")
    };
    if import_audio.clicked() {
        *import_media = Some(("audio", None));
    }
}

fn motion_template_catalog_controls(
    ui: &mut egui::Ui,
    search: &mut String,
    category_id: &mut String,
    categories: &[Value],
    import_media: &mut Option<(&'static str, Option<usize>)>,
    compact: bool,
) {
    if compact {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label("Rechercher");
                ui.add(
                    egui::TextEdit::singleline(search)
                        .id(egui::Id::new("motion-template-search"))
                        .hint_text("nom, catégorie, usage, tags…")
                        .desired_width(ui.available_width()),
                );
            });
            let width = ui.available_width();
            motion_template_category_combo(ui, categories, category_id, Some(width));
            ui.horizontal_wrapped(|ui| {
                motion_template_import_buttons(ui, import_media, true);
            });
        });
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label("Rechercher");
            ui.add(
                egui::TextEdit::singleline(search)
                    .id(egui::Id::new("motion-template-search"))
                    .hint_text("nom, catégorie, usage, tags…")
                    .desired_width(260.0),
            );
            motion_template_category_combo(ui, categories, category_id, None);
            motion_template_import_buttons(ui, import_media, false);
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn motion_template_picker(
    ui: &mut egui::Ui,
    all_templates: &[Value],
    draft: &mut crate::motion_templates::Draft,
    category_id: &str,
    catalog_mode: &str,
    query: &str,
    error: &mut Option<String>,
    full_width: bool,
) -> bool {
    let selected_text = crate::motion_templates::template(&draft.template_id)
        .ok()
        .and_then(|item| item.get("name").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| draft.template_id.clone());
    let mut combo = egui::ComboBox::from_id_salt("motion-template-picker");
    if full_width {
        combo = combo.width(ui.available_width());
    }
    let mut changed = false;
    combo.selected_text(selected_text).show_ui(ui, |ui| {
        for item in all_templates.iter().filter(|item| {
            let same_category = category_id.is_empty()
                || item.get("categoryId").and_then(Value::as_str) == Some(category_id);
            let is_pipeline = item.get("pipeline").is_some_and(Value::is_object);
            let same_collection =
                catalog_mode == "all" || (catalog_mode == "specialized") == is_pipeline;
            let description = serde_json::to_string(item)
                .unwrap_or_default()
                .to_lowercase();
            same_category && same_collection && (query.is_empty() || description.contains(query))
        }) {
            let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
            let name = item.get("name").and_then(Value::as_str).unwrap_or(id);
            if ui.selectable_label(draft.template_id == id, name).clicked()
                && draft.template_id != id
            {
                match draft.switch_template(id) {
                    Ok(()) => changed = true,
                    Err(message) => *error = Some(message),
                }
            }
        }
    });
    changed
}

#[allow(clippy::too_many_arguments)]
fn motion_template_slot_actions(
    ui: &mut egui::Ui,
    slot: &mut crate::motion_templates::MediaSlot,
    slot_index: usize,
    total_slots: usize,
    image_mode: &str,
    changed: &mut bool,
    import_media: &mut Option<(&'static str, Option<usize>)>,
    export_media_slot: &mut Option<usize>,
    move_slot: &mut Option<(usize, isize)>,
    remove_slot_index: &mut Option<usize>,
) {
    if ui.small_button("Choisir image").clicked() {
        *import_media = Some(("image", Some(slot_index)));
    }
    if !slot.media_id.is_empty() && ui.small_button("Enregistrer copie…").clicked() {
        *export_media_slot = Some(slot_index);
    }
    if ui
        .small_button("↑")
        .on_hover_text("Déplacer cette image vers le haut")
        .clicked()
        && slot_index > 0
    {
        *move_slot = Some((slot_index, -1));
    }
    if ui
        .small_button("↓")
        .on_hover_text("Déplacer cette image vers le bas")
        .clicked()
        && slot_index + 1 < total_slots
    {
        *move_slot = Some((slot_index, 1));
    }
    if image_mode == "provided-images" && ui.small_button("Retirer").clicked() {
        *remove_slot_index = Some(slot_index);
    }
    egui::ComboBox::from_id_salt(("motion-template-crop", slot.index))
        .selected_text(&slot.crop_mode)
        .show_ui(ui, |ui| {
            *changed |= ui
                .selectable_value(&mut slot.crop_mode, "cover".to_owned(), "cover · remplir")
                .changed();
            *changed |= ui
                .selectable_value(
                    &mut slot.crop_mode,
                    "contain".to_owned(),
                    "contain · tout voir",
                )
                .changed();
        });
}

impl TrackContentApp {
    pub(super) fn complete_motion_template_io(
        &mut self,
        operation: &str,
        payload: super::capcut_support::CapCutIoPayload,
        ctx: &egui::Context,
    ) {
        match operation {
            "motion.draft.loaded" => {
                let Ok(loaded) = payload.downcast::<MotionDraftLoad>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse de chargement du brouillon Motion invalide.".to_owned());
                    return;
                };
                let workspace = &mut self.workspaces.motion_template_workspace;
                workspace.expected_revision = loaded.expected_revision;
                match loaded.raw.as_deref() {
                    Some(raw) => {
                        match serde_json::from_str::<crate::motion_templates::Draft>(raw) {
                            Ok(draft) => match draft.validate() {
                                Ok(()) => {
                                    workspace.draft = Some(draft);
                                    workspace.error = None;
                                }
                                Err(error) => {
                                    workspace.draft = None;
                                    workspace.error = Some(format!(
                                        "Le brouillon Motion HyperFrames est invalide : {error}"
                                    ));
                                }
                            },
                            Err(error) => {
                                workspace.draft = None;
                                workspace.error = Some(format!(
                                    "Le brouillon Motion HyperFrames ne peut pas être lu : {error}"
                                ));
                            }
                        }
                    }
                    None => {
                        let first = crate::motion_templates::templates()
                            .ok()
                            .and_then(|items| items.first().cloned());
                        workspace.draft = first
                            .and_then(|item| {
                                item.get("id").and_then(Value::as_str).map(str::to_owned)
                            })
                            .and_then(|id| {
                                crate::motion_templates::Draft::create(&id, 30, "fixed-cadence", 1)
                                    .ok()
                            });
                        workspace.error = workspace.draft.is_none().then(|| {
                            "Impossible de préparer le brouillon Motion HyperFrames initial."
                                .to_owned()
                        });
                    }
                }
            }
            "motion.draft.saved" => {
                let Ok(saved) = payload.downcast::<MotionDraftSaved>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse de sauvegarde du brouillon Motion invalide.".to_owned());
                    return;
                };
                let current_raw = self
                    .workspaces
                    .motion_template_workspace
                    .draft
                    .as_ref()
                    .and_then(|draft| serde_json::to_string(draft).ok());
                if current_raw.as_deref() == Some(saved.raw.as_str()) {
                    self.workspaces.motion_template_workspace.request_path = None;
                    self.workspaces.motion_template_workspace.request_id.clear();
                    self.workspaces.motion_template_workspace.preflight = None;
                    self.workspaces.motion_template_workspace.error = saved.warning;
                    if self.workspaces.motion_template_workspace.error.is_none() {
                        self.workspaces.motion_template_workspace.notice =
                            Some("Brouillon Motion enregistré localement.".to_owned());
                    }
                } else {
                    self.persist_motion_template_draft();
                }
            }
            "motion.manifest.exported" | "motion.recipe.exported" => {
                let Ok(saved) = payload.downcast::<MotionTemplateExportSaved>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse d’export Motion invalide.".to_owned());
                    return;
                };
                self.workspaces.motion_template_workspace.last_export_path =
                    Some(saved.saved.artifact.storage_ref.clone().into());
                self.workspaces.motion_template_workspace.notice = Some(saved.notice);
                self.shell.operations = saved.operations;
                self.shell.artifacts = saved.artifacts;
                self.workspaces.motion_template_workspace.error = None;
            }
            "motion.request.prepared" => {
                let Ok(saved) = payload.downcast::<MotionTemplateRequestSaved>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse de préparation de la demande Motion invalide.".to_owned());
                    return;
                };
                let script_id = "video.motion-template-preflight";
                self.workspaces.motion_template_workspace.request_path =
                    Some(saved.request_path.clone());
                self.workspaces.motion_template_workspace.request_id = saved.request_id;
                self.workspaces
                    .motion_template_workspace
                    .registered_run_id
                    .clear();
                self.shell.module_action_id = script_id.to_owned();
                self.scripts.selected_id = script_id.to_owned();
                self.scripts.inputs.clear();
                self.scripts.inputs.insert(
                    "requestPath".to_owned(),
                    saved.request_path.display().to_string(),
                );
                self.scripts.plan = None;
                self.workspaces.motion_template_workspace.notice = Some("Demande v1 créée dans agent-inputs; le précontrôle HyperFrames est disponible dans les actions allowlistées ci-dessous.".to_owned());
                self.workspaces.motion_template_workspace.error = None;
            }
            "motion.render.persisted" => {
                let Ok(saved) = payload.downcast::<MotionTemplateRunSaved>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse d’enregistrement du rendu Motion invalide.".to_owned());
                    return;
                };
                self.shell.operations = saved.operations;
                self.shell.artifacts = saved.artifacts;
                if let Some(reason) = saved.failure_reason {
                    self.workspaces.motion_template_workspace.error = Some(reason);
                } else {
                    self.workspaces.motion_template_workspace.error = None;
                    self.workspaces.motion_template_workspace.notice = Some(format!(
                        "MP4 vérifié et inscrit dans l’opération {}.",
                        saved.operation_id
                    ));
                }
                self.workspaces.motion_template_workspace.request_path = None;
                self.workspaces.motion_template_workspace.preflight = None;
                if self.shell.module_action_id == "video.motion-template-render" {
                    self.shell.module_action_id.clear();
                    self.scripts.inputs.clear();
                    self.scripts.plan = None;
                }
            }
            "motion.media.imported" => {
                let Ok(imported) = payload.downcast::<MotionTemplateMediaImport>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse d’import des médias Motion invalide.".to_owned());
                    return;
                };
                let current_draft = self.workspaces.motion_template_workspace.draft.clone();
                let draft_changed_during_import = current_draft
                    .as_ref()
                    .is_some_and(|draft| draft != &imported.base_draft);
                let mut merged_draft = current_draft.unwrap_or_else(|| imported.base_draft.clone());
                let merge_error = merge_motion_template_media_import(
                    &mut merged_draft,
                    &imported.base_draft,
                    &imported.draft,
                );
                if !draft_changed_during_import {
                    merged_draft = imported.draft.clone();
                    self.workspaces.motion_template_workspace.request_path = None;
                    self.workspaces.motion_template_workspace.request_id.clear();
                }
                self.workspaces.motion_template_workspace.draft = Some(merged_draft.clone());
                self.workspaces.motion_template_workspace.preflight = None;
                self.workspaces.motion_template_workspace.error =
                    match (imported.error.clone(), merge_error) {
                        (Some(import_error), Some(merge_error)) => {
                            Some(format!("{import_error} {merge_error}"))
                        }
                        (Some(error), None) | (None, Some(error)) => Some(error),
                        (None, None) => None,
                    };
                if self.workspaces.motion_template_workspace.error.is_none() {
                    self.workspaces.motion_template_workspace.notice = Some(format!(
                        "{} média(s) vérifié(s), copiés et conservés dans le brouillon Motion.",
                        imported.imported_count
                    ));
                }
                if draft_changed_during_import {
                    self.persist_motion_template_draft();
                }
            }
            "motion.media.exported" => {
                let Ok(destination) = payload.downcast::<PathBuf>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse d’export du média Motion invalide.".to_owned());
                    return;
                };
                self.workspaces.motion_template_workspace.notice = Some(format!(
                    "Image vérifiée enregistrée dans {}.",
                    destination.display()
                ));
                self.workspaces.motion_template_workspace.error = None;
            }
            "motion.manifest.read" => {
                let Ok(raw) = payload.downcast::<String>() else {
                    self.workspaces.motion_template_workspace.error =
                        Some("Réponse de lecture du manifeste Motion invalide.".to_owned());
                    return;
                };
                ctx.copy_text(*raw);
                self.workspaces.motion_template_workspace.error = None;
                self.workspaces.motion_template_workspace.notice =
                    Some("Manifeste Motion copié dans le presse-papiers.".to_owned());
            }
            _ => {
                self.workspaces.motion_template_workspace.error =
                    Some(format!("Réponse Motion non prise en charge : {operation}"))
            }
        }
    }

    pub(super) fn ensure_motion_template_draft_loaded(&mut self) {
        if self.workspaces.motion_template_workspace.loaded_project_id == self.shell.project_id {
            return;
        }
        let workspace = &mut self.workspaces.motion_template_workspace;
        workspace.loaded_project_id = self.shell.project_id.clone();
        workspace.error = None;
        workspace.notice = None;
        workspace.last_export_path = None;
        if self.shell.project_id.is_empty() {
            workspace.draft = None;
            workspace.expected_revision = 0;
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            workspace.draft = None;
            workspace.error =
                Some("Le projet actif n’est pas chargé dans la bibliothèque Desktop.".to_owned());
            return;
        };
        workspace.expected_revision = project.current_revision;
        let key = format!("motion-template-draft:{}", self.shell.project_id);
        let project_id = self.shell.project_id.clone();
        let expected_revision = project.current_revision;
        self.queue_capcut_io("motion.draft.loaded", project_id.clone(), move || {
            let raw = Database::open()?.setting_text(&key)?;
            Ok(Box::new(MotionDraftLoad {
                raw,
                expected_revision,
            }))
        });
    }

    fn persist_motion_template_draft(&mut self) {
        self.workspaces.motion_template_workspace.preflight = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.as_ref() else {
            return;
        };
        if let Err(error) = draft.validate() {
            self.workspaces.motion_template_workspace.error = Some(error);
            return;
        }
        let serialized = match serde_json::to_string(draft) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(format!(
                    "Impossible de sérialiser le brouillon Motion HyperFrames : {error}"
                ));
                return;
            }
        };
        let key = format!("motion-template-draft:{}", self.shell.project_id);
        let saved_raw = serialized.clone();
        let warning = self.workspaces.motion_template_workspace.error.clone();
        self.queue_capcut_io(
            "motion.draft.saved",
            self.shell.project_id.clone(),
            move || {
                Database::open()?.set_setting_text(&key, &serialized)?;
                Ok(Box::new(MotionDraftSaved {
                    raw: saved_raw.clone(),
                    warning: warning.clone(),
                }))
            },
        );
    }

    fn export_motion_template_manifest(&mut self) {
        self.workspaces.motion_template_workspace.error = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.clone() else {
            return;
        };
        let request = crate::motion_templates::ExportRequest {
            schema_version: 1,
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_template_workspace.expected_revision,
            draft,
        };
        let project_id = request.project_id.clone();
        let operation_id = format!("motion-template-export-{}", uuid::Uuid::new_v4().simple());
        self.queue_capcut_io("motion.manifest.exported", project_id.clone(), move || {
            let saved = save_motion_template_ui_export(&request, operation_id.clone(), false)?;
            let database = Database::open()?;
            Ok(Box::new(MotionTemplateExportSaved {
                notice: format!(
                    "Manifeste enregistré dans Opérations et résultats · SHA-256 {}.",
                    &saved.artifact.sha256[..12]
                ),
                saved,
                operations: database.list_operations(&project_id)?,
                artifacts: database.list_artifacts(&project_id)?,
            }))
        });
    }

    fn export_motion_template_recipe(&mut self) {
        self.workspaces.motion_template_workspace.error = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.clone() else {
            return;
        };
        let request = crate::motion_templates::ExportRequest {
            schema_version: 1,
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_template_workspace.expected_revision,
            draft,
        };
        let project_id = request.project_id.clone();
        let operation_id = format!("motion-template-recipe-{}", uuid::Uuid::new_v4().simple());
        self.queue_capcut_io("motion.recipe.exported", project_id.clone(), move || {
            let saved = save_motion_template_ui_export(&request, operation_id.clone(), true)?;
            let database = Database::open()?;
            Ok(Box::new(MotionTemplateExportSaved {
                notice: format!("Recette d’automatisation enregistrée dans Opérations et résultats · SHA-256 {}.", &saved.artifact.sha256[..12]),
                saved,
                operations: database.list_operations(&project_id)?,
                artifacts: database.list_artifacts(&project_id)?,
            }))
        });
    }

    fn copy_motion_template_manifest(&mut self, path: PathBuf) {
        self.queue_capcut_io(
            "motion.manifest.read",
            self.shell.project_id.clone(),
            move || {
                let raw = read_motion_template_text_bounded(
                    &path,
                    MOTION_TEMPLATE_MANIFEST_MAX_BYTES,
                    "manifeste Motion",
                )?;
                Ok(Box::new(raw))
            },
        );
    }

    fn prepare_motion_template_request(&mut self) {
        self.workspaces.motion_template_workspace.error = None;
        self.workspaces.motion_template_workspace.notice = None;
        let Some(draft) = self.workspaces.motion_template_workspace.draft.clone() else {
            return;
        };
        let local_preflight = match draft.preflight() {
            Ok(preflight) if preflight.ready => preflight,
            Ok(preflight) => {
                self.workspaces.motion_template_workspace.error =
                    Some(preflight.blockers.join(" · "));
                return;
            }
            Err(error) => {
                self.workspaces.motion_template_workspace.error = Some(error);
                return;
            }
        };
        let _ = local_preflight;
        if self.shell.project_id.is_empty() || self.shell.project_id == "desktop-global" {
            self.workspaces.motion_template_workspace.error =
                Some("Sélectionnez un projet natif avant de rendre un template Motion.".to_owned());
            return;
        }
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.workspaces.motion_template_workspace.error =
                Some("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible de créer la demande Motion.".to_owned());
            return;
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let request = json!({
            "format": "track-content-motion-template-request-v1", "schema_version": 1,
            "request_id": request_id, "project_id": self.shell.project_id,
            "expected_revision": self.workspaces.motion_template_workspace.expected_revision,
            "quality": self.workspaces.motion_template_workspace.quality, "draft": draft,
        });
        let request_dir = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("agent-inputs");
        let project_id = self.shell.project_id.clone();
        let request_id_result = request_id.clone();
        self.queue_capcut_io("motion.request.prepared", project_id, move || {
            std::fs::create_dir_all(&request_dir)
                .map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
            let metadata = std::fs::symlink_metadata(&request_dir)
                .map_err(|error| format!("Impossible de contrôler agent-inputs : {error}"))?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err("agent-inputs doit être un dossier local ordinaire.".to_owned());
            }
            let request_path =
                request_dir.join(format!("motion-template-{request_id_result}.json"));
            let serialized = serde_json::to_vec_pretty(&request)
                .map_err(|error| format!("Impossible de sérialiser la demande Motion : {error}"))?;
            if serialized.len() > 1024 * 1024 {
                return Err("La demande Motion dépasse 1 Mio.".to_owned());
            }
            super::capcut_support::write_capcut_file_idempotent(&request_path, &serialized)
                .map_err(|error| format!("Écriture de la demande Motion impossible : {error}"))?;
            Ok(Box::new(MotionTemplateRequestSaved {
                request_id: request_id_result.clone(),
                request_path,
            }))
        });
    }

    fn prepare_motion_template_render_action(&mut self) {
        let Some(request_path) = self
            .workspaces
            .motion_template_workspace
            .request_path
            .clone()
        else {
            self.workspaces.motion_template_workspace.error = Some(
                "Créez une demande Motion et terminez son précontrôle avant de préparer le MP4."
                    .to_owned(),
            );
            return;
        };
        let ready = self
            .workspaces
            .motion_template_workspace
            .preflight
            .as_ref()
            .is_some_and(|preflight| {
                preflight.get("ready").and_then(Value::as_bool) == Some(true)
                    && preflight.get("projectId").and_then(Value::as_str)
                        == Some(self.shell.project_id.as_str())
                    && preflight.get("quality").and_then(Value::as_str)
                        == Some(self.workspaces.motion_template_workspace.quality.as_str())
                    && preflight.get("requestId").and_then(Value::as_str)
                        == Some(
                            self.workspaces
                                .motion_template_workspace
                                .request_id
                                .as_str(),
                        )
            });
        if !ready {
            self.workspaces.motion_template_workspace.error = Some("Le précontrôle exécuté ne correspond pas au projet, à la qualité ou à la demande active.".to_owned());
            return;
        }
        let script_id = "video.motion-template-render";
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.scripts
            .inputs
            .insert("requestPath".to_owned(), request_path.display().to_string());
        self.scripts.plan = None;
        self.send_script_request("module-action.plan", "plan", json!({"script_id":script_id,"inputs":{"requestPath":request_path.display().to_string()}}));
    }

    pub(super) fn process_motion_template_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "video.motion-template-preflight" | "video.motion-template-render"
        ) {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let receipt = run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| {
                entry
                    .get("message")
                    .and_then(Value::as_str)
                    .and_then(|line| serde_json::from_str::<Value>(line).ok())
            });
        if script_id == "video.motion-template-preflight" {
            if status != "completed" {
                self.workspaces.motion_template_workspace.preflight = None;
                self.workspaces.motion_template_workspace.error = Some(
                    run.get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Le précontrôle Motion a échoué.")
                        .to_owned(),
                );
                return;
            }
            let Some(preflight) = receipt else {
                self.workspaces.motion_template_workspace.error =
                    Some("Le précontrôle Motion s’est terminé sans reçu JSON.".to_owned());
                return;
            };
            let path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
                == self
                    .workspaces
                    .motion_template_workspace
                    .request_path
                    .as_ref()
                    .map(|path| path.to_string_lossy().to_string())
                    .as_deref();
            let valid = preflight.get("format").and_then(Value::as_str)
                == Some("track-content-motion-template-preflight-v1")
                && preflight.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                && preflight.get("ready").and_then(Value::as_bool) == Some(true)
                && preflight.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
                && preflight.get("expectedRevision").and_then(Value::as_i64)
                    == Some(self.workspaces.motion_template_workspace.expected_revision)
                && preflight.get("quality").and_then(Value::as_str)
                    == Some(self.workspaces.motion_template_workspace.quality.as_str())
                && preflight.get("requestId").and_then(Value::as_str)
                    == Some(
                        self.workspaces
                            .motion_template_workspace
                            .request_id
                            .as_str(),
                    )
                && path_matches;
            if valid {
                self.workspaces.motion_template_workspace.preflight = Some(preflight);
                self.workspaces.motion_template_workspace.error = None;
                self.workspaces.motion_template_workspace.notice = Some("Précontrôle HyperFrames réussi; dépendances, médias, destination et bail d’admission vérifiés.".to_owned());
            } else {
                self.workspaces.motion_template_workspace.preflight = None;
                self.workspaces.motion_template_workspace.error = Some("Le reçu du précontrôle ne correspond pas à la demande, au projet ou à la révision.".to_owned());
            }
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        if run_id.is_empty()
            || self.workspaces.motion_template_workspace.registered_run_id == run_id
        {
            return;
        }
        self.workspaces.motion_template_workspace.registered_run_id = run_id.to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project_id.is_empty() || project_id == "desktop-global" {
            self.workspaces.motion_template_workspace.error =
                Some("Le projet du rendu Motion est invalide.".to_owned());
            return;
        }
        let request_id = self.workspaces.motion_template_workspace.request_id.clone();
        let expected_revision = self.workspaces.motion_template_workspace.expected_revision;
        let draft_id = self.draft_id_if_project(project_id).map(str::to_owned);
        let quality = self.workspaces.motion_template_workspace.quality.clone();
        let template_id = self
            .workspaces
            .motion_template_workspace
            .draft
            .as_ref()
            .map(|draft| draft.template_id.clone());
        let request_path_matches = run.pointer("/inputs/requestPath").and_then(Value::as_str)
            == self
                .workspaces
                .motion_template_workspace
                .request_path
                .as_ref()
                .map(|path| path.to_string_lossy().to_string())
                .as_deref();
        let receipt = receipt.clone();
        let run = run.clone();
        let project_key = project_id.to_owned();
        let run_key = run_id.to_owned();
        let can_save_receipt =
            status == "completed" && project_id == self.shell.project_id && request_path_matches;
        let start_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let complete_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        self.queue_capcut_io("motion.render.persisted", project_key.clone(), move || {
            let receipt_result = if can_save_receipt {
                receipt.as_ref()
                    .ok_or_else(|| "Le renderer Motion s’est terminé sans reçu MP4.".to_owned())
                    .and_then(|receipt| crate::motion_templates::save_render_receipt(
                        &project_key, &request_id, &run_key, expected_revision, draft_id.as_deref(),
                        receipt, start_ms, complete_ms,
                    ))
            } else {
                Err(run.get("error").and_then(Value::as_str)
                    .unwrap_or("Le rendu Motion a échoué ou le contexte du projet a changé.").to_owned())
            };
            let (operation_id, failure_reason) = match receipt_result {
                Ok(operation_id) => (operation_id, None),
                Err(reason) => {
                    let created_at = run.get("createdAt").and_then(parse_run_timestamp_ms).unwrap_or_default();
                    let started_at = run.get("startedAt").and_then(parse_run_timestamp_ms);
                    let completed_at = run.get("completedAt").and_then(parse_run_timestamp_ms);
                    let failed = OperationRecord {
                        operation_id: format!("motion-template-render-{run_key}"), project_id: project_key.clone(),
                        draft_id: draft_id.clone(), tool_id: "motion".to_owned(),
                        status: if run.get("status").and_then(Value::as_str) == Some("cancelled") { "cancelled" } else { "failed" }.to_owned(),
                        settings: json!({"quality":quality,"templateId":template_id}),
                        inputs: json!({"requestId":request_id,"requestPath":run.pointer("/inputs/requestPath")}),
                        outputs: json!({}), error: Some(reason.clone()), created_at_ms: created_at,
                        started_at_ms: started_at, completed_at_ms: completed_at,
                        duration_ms: started_at.zip(completed_at).map(|(start,end)| (end-start).max(0)),
                    };
                    Database::open()?.save_operation_record(&failed)?;
                    (failed.operation_id, Some(reason))
                }
            };
            let database = Database::open()?;
            Ok(Box::new(MotionTemplateRunSaved {
                operation_id,
                failure_reason,
                operations: database.list_operations(&project_key)?,
                artifacts: database.list_artifacts(&project_key)?,
            }))
        });
    }

    fn import_motion_template_media(
        &mut self,
        kind: &'static str,
        slot_index: Option<usize>,
        ctx: egui::Context,
    ) {
        let (label, extensions) = match kind {
            "image" => ("Images PNG/JPEG/WebP", vec!["png", "jpg", "jpeg", "webp"]),
            "video" => ("Vidéo MP4/WebM", vec!["mp4", "webm"]),
            _ => (
                "Audio MP3/WAV/M4A/OGG/AAC",
                vec!["mp3", "wav", "m4a", "ogg", "aac"],
            ),
        };
        let multi_select = kind == "image" && slot_index.is_none();
        let title = if multi_select {
            "Importer les images du storyboard".to_owned()
        } else {
            format!("Choisir {label}")
        };
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter(label, &extensions);
        if multi_select {
            let picker = dialog.pick_files();
            let future = async move {
                picker.await.map(|files| {
                    files
                        .into_iter()
                        .map(|file| file.path().to_path_buf())
                        .collect::<Vec<PathBuf>>()
                })
            };
            self.open_capcut_file_dialog(
                super::capcut_support::CapCutDialogIntent::MotionImportMedia { kind, slot_index },
                future,
                ctx,
            );
        } else {
            let picker = dialog.pick_file();
            let future = async move { picker.await.map(|file| vec![file.path().to_path_buf()]) };
            self.open_capcut_file_dialog(
                super::capcut_support::CapCutDialogIntent::MotionImportMedia { kind, slot_index },
                future,
                ctx,
            );
        }
    }

    pub(super) fn complete_motion_template_dialog(
        &mut self,
        intent: super::capcut_support::CapCutDialogIntent,
        paths: Vec<PathBuf>,
    ) {
        match intent {
            super::capcut_support::CapCutDialogIntent::MotionImportMedia { kind, slot_index } => {
                self.import_motion_template_media_selected(kind, slot_index, paths);
            }
            super::capcut_support::CapCutDialogIntent::MotionExportMedia { media_id } => {
                if let Some(destination) = paths.into_iter().next() {
                    self.export_motion_template_media_to(media_id, destination);
                }
            }
            _ => {}
        }
    }

    fn import_motion_template_media_selected(
        &mut self,
        kind: &'static str,
        slot_index: Option<usize>,
        files: Vec<PathBuf>,
    ) {
        if files.is_empty() {
            return;
        }
        let project_id = self.shell.project_id.clone();
        if project_id.is_empty() || project_id == "desktop-global" {
            self.workspaces.motion_template_workspace.error =
                Some("Sélectionnez un projet natif avant d’importer des médias Motion.".to_owned());
            return;
        }
        if kind == "image" && slot_index.is_none() {
            let empty_slots = self
                .workspaces
                .motion_template_workspace
                .draft
                .as_ref()
                .map(|draft| {
                    draft
                        .slots
                        .iter()
                        .filter(|slot| slot.media_id.is_empty())
                        .count()
                })
                .unwrap_or_default();
            if files.len() > empty_slots {
                self.workspaces.motion_template_workspace.error = Some(format!(
                    "{} images sélectionnées pour {empty_slots} emplacement(s) vide(s). Importez moins d’images ou augmentez la durée.",
                    files.len()
                ));
                return;
            }
        }
        let Some(draft) = self.workspaces.motion_template_workspace.draft.as_ref() else {
            return;
        };
        let base_draft = draft.clone();
        let empty_slot_indices: Vec<usize> = if kind == "image" && slot_index.is_none() {
            draft
                .slots
                .iter()
                .enumerate()
                .filter_map(|(index, slot)| slot.media_id.is_empty().then_some(index))
                .collect()
        } else {
            Vec::new()
        };
        let kind = kind.to_owned();
        self.workspaces.motion_template_workspace.preflight = None;
        let cached_result = Arc::new(Mutex::new(None::<MotionTemplateMediaImport>));
        let worker_cache = Arc::clone(&cached_result);
        self.queue_capcut_io("motion.media.imported", project_id.clone(), move || {
            let prepared = {
                let mut cached = worker_cache.lock().map_err(|_| "État de reprise de l’import Motion indisponible.".to_owned())?;
                if cached.is_none() {
                    let mut draft = base_draft.clone();
                    let mut assets = Vec::new();
                    let mut error = None;
                    for source in &files {
                        match copy_motion_template_asset(source, &project_id, &kind) {
                            Ok(asset) => assets.push(asset),
                            Err(reason) => { error = Some(reason); break; }
                        }
                    }
                    let mut imported_count = 0usize;
                    for asset in assets {
                        match kind.as_str() {
                            "image" => {
                                let index = slot_index.unwrap_or_else(|| empty_slot_indices.get(imported_count).copied().unwrap_or(draft.slots.len()));
                                let Some(slot) = draft.slots.get_mut(index) else {
                                    error.get_or_insert_with(|| "Le nombre d’images importées dépasse les emplacements du storyboard.".to_owned());
                                    break;
                                };
                                slot.media_id = asset.asset_id;
                                slot.media_name = asset.name;
                                slot.width = asset.width;
                                slot.height = asset.height;
                                slot.aspect_ratio = if asset.height > 0 { asset.width as f64 / asset.height as f64 } else { 0.0 };
                            }
                            "video" => {
                                draft.background_video_asset_id = asset.asset_id;
                                draft.background_video_name = asset.name;
                                draft.background_mode = "video".to_owned();
                            }
                            _ => {
                                draft.voice_asset_id = asset.asset_id;
                                draft.voice_name = asset.name;
                            }
                        }
                        imported_count += 1;
                    }
                    draft.updated_at = format!("unix-ms:{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
                    *cached = Some(MotionTemplateMediaImport {
                        base_draft: base_draft.clone(),
                        draft,
                        imported_count,
                        error,
                    });
                }
                cached.as_ref().expect("import préparé").clone()
            };
            prepared.draft.validate()?;
            let serialized = serde_json::to_string(&prepared.draft)
                .map_err(|error| format!("Impossible de préparer le brouillon Motion HyperFrames : {error}"))?;
            let key = format!("motion-template-draft:{project_id}");
            Database::open()?.set_setting_text(&key, &serialized)?;
            Ok(Box::new(prepared))
        });
    }

    fn export_motion_template_slot_media(&mut self, slot_index: usize, ctx: egui::Context) {
        if self.shell.project_id.is_empty() {
            return;
        }
        let Some(slot) = self
            .workspaces
            .motion_template_workspace
            .draft
            .as_ref()
            .and_then(|draft| draft.slots.get(slot_index))
            .cloned()
        else {
            self.workspaces.motion_template_workspace.error =
                Some("Emplacement image introuvable.".to_owned());
            return;
        };
        if slot.media_id.is_empty() || !slot.media_id.starts_with("media-") {
            self.workspaces.motion_template_workspace.error =
                Some("Cet emplacement ne contient pas d’image Desktop à enregistrer.".to_owned());
            return;
        }
        let media_id = slot.media_id.clone();
        let picker = rfd::AsyncFileDialog::new()
            .set_title("Enregistrer une copie vérifiée de l’image")
            .set_file_name(slot.media_name)
            .save_file();
        let future = async move { picker.await.map(|file| vec![file.path().to_path_buf()]) };
        self.open_capcut_file_dialog(
            super::capcut_support::CapCutDialogIntent::MotionExportMedia { media_id },
            future,
            ctx,
        );
    }

    fn export_motion_template_media_to(&mut self, media_id: String, destination: PathBuf) {
        let project_id = self.shell.project_id.clone();
        self.queue_capcut_io("motion.media.exported", project_id.clone(), move || {
            let local_app_data = crate::desktop_data::local_root_os().map(PathBuf::from)
                .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
            let media_root = local_app_data.join("TrackContent").join("Desktop").join("motion-media");
            let data_path = media_root.join(format!("{media_id}.bin"));
            let metadata_path = media_root.join(format!("{media_id}.json"));
            let root = media_root.canonicalize().map_err(|error| format!("Bibliothèque de médias inaccessible : {error}"))?;
            let data = data_path.canonicalize().map_err(|error| format!("Image Desktop introuvable : {error}"))?;
            let metadata = std::fs::symlink_metadata(&metadata_path).map_err(|error| format!("Métadonnées de l’image absentes : {error}"))?;
            if !data.starts_with(&root)
                || !metadata.is_file()
                || metadata.file_type().is_symlink()
                || metadata.len() > MOTION_TEMPLATE_MEDIA_METADATA_MAX_BYTES
            {
                return Err("Le média n’est pas un fichier Desktop ordinaire ou sort de sa bibliothèque.".to_owned());
            }
            let info = std::fs::symlink_metadata(&data).map_err(|error| format!("Métadonnées image indisponibles : {error}"))?;
            if !info.is_file()
                || info.file_type().is_symlink()
                || info.len() == 0
                || info.len() > MOTION_TEMPLATE_MEDIA_MAX_BYTES
            {
                return Err("L’image Desktop est vide, trop grande ou n’est pas un fichier ordinaire.".to_owned());
            }
            let metadata_bytes = read_motion_template_bytes_bounded(
                &metadata_path,
                MOTION_TEMPLATE_MEDIA_METADATA_MAX_BYTES,
                "métadonnées de l’image Desktop",
            )?;
            let stored: Value = serde_json::from_slice(&metadata_bytes)
                .map_err(|error| format!("Métadonnées image invalides : {error}"))?;
            let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
            if stored.get("assetId").and_then(Value::as_str) != Some(media_id.as_str())
                || stored.get("projectIdHash").and_then(Value::as_str) != Some(&project_hash[..32])
                || stored.get("sha256").and_then(Value::as_str).is_none() {
                return Err("L’image ou ses métadonnées ne correspondent pas au projet actif.".to_owned());
            }
            let bytes = read_motion_template_bytes_bounded(
                &data,
                MOTION_TEMPLATE_MEDIA_MAX_BYTES,
                "image Desktop",
            )?;
            let stored_size = stored
                .get("sizeBytes")
                .and_then(Value::as_u64)
                .ok_or_else(|| "La taille de l’image est absente de ses métadonnées.".to_owned())?;
            if stored_size != bytes.len() as u64 {
                return Err("La taille de l’image Desktop ne correspond plus à son reçu.".to_owned());
            }
            let digest = format!("{:x}", Sha256::digest(&bytes));
            if stored.get("sha256").and_then(Value::as_str) != Some(digest.as_str()) {
                return Err("L’empreinte de l’image Desktop ne correspond plus à son reçu.".to_owned());
            }
            let mut output = std::fs::File::create(&destination)
                .map_err(|error| format!("Impossible de créer la copie d’image : {error}"))?;
            output.write_all(&bytes)
                .and_then(|_| output.sync_all())
                .map_err(|error| format!("Écriture durable de la copie d’image échouée : {error}"))?;
            Ok(Box::new(destination.clone()))
        });
    }

    pub(super) fn motion_templates_screen(&mut self, ui: &mut egui::Ui) {
        self.activate_capcut_io_project();
        self.poll_capcut_io(ui.ctx());
        self.capcut_io_status_ui(ui);
        self.ensure_motion_template_draft_loaded();
        ui.label(format!(
            "{} templates · projectId {} · draftId CapCut {}",
            crate::motion_templates::templates()
                .map(|items| items.len())
                .unwrap_or_default(),
            if self.shell.project_id.is_empty() {
                "aucun"
            } else {
                &self.shell.project_id
            },
            if self.shell.draft_id.is_empty() {
                "aucune liaison"
            } else {
                &self.shell.draft_id
            }
        ));
        if self.shell.project_id.is_empty() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Sélectionnez un projet natif pour créer un storyboard HyperFrames.",
            );
            if ui.button("Choisir un projet…").clicked() {
                self.open_project_sidebar();
            }
            return;
        }
        if let Some(error) = &self.workspaces.motion_template_workspace.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.workspaces.motion_template_workspace.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        ui.horizontal(|ui| {
            ui.label("Qualité de rendu");
            let mut selected = self.workspaces.motion_template_workspace.quality.clone();
            egui::ComboBox::from_id_salt("motion-template-quality")
                .selected_text(if selected == "final" {
                    "Final · 1080p"
                } else {
                    "Aperçu · 540p"
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected, "preview".to_owned(), "Aperçu · 540p");
                    ui.selectable_value(&mut selected, "final".to_owned(), "Final · 1080p");
                });
            if selected != self.workspaces.motion_template_workspace.quality {
                self.workspaces.motion_template_workspace.quality = selected;
                self.workspaces.motion_template_workspace.preflight = None;
            }
        });
        if let Some(request_path) = &self.workspaces.motion_template_workspace.request_path {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Demande agent : {}", request_path.display()));
                if ui.button("Copier le chemin de demande").clicked() {
                    ui.ctx().copy_text(request_path.display().to_string());
                }
            });
        }
        if let Some(path) = self
            .workspaces
            .motion_template_workspace
            .last_export_path
            .clone()
        {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(path.display().to_string());
                if ui.button("Copier le manifeste").clicked() {
                    self.copy_motion_template_manifest(path.clone());
                }
                if ui.button("Résultats >").clicked() {
                    self.shell.screen = Screen::Home;
                    self.shell.operations_search = "motion".to_owned();
                    self.refresh_operations();
                    super::home_dashboard_ui::request_unified_zone_focus(
                        ui.ctx(),
                        super::home_dashboard_ui::UnifiedZone::Operations,
                    );
                }
            });
        }
        let Ok(all_templates) = crate::motion_templates::templates() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Catalogue de templates indisponible.",
            );
            return;
        };
        let categories = crate::motion_templates::catalog()
            .ok()
            .and_then(|catalog| catalog.get("categories").and_then(Value::as_array).cloned())
            .unwrap_or_default();
        let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le brouillon n’a pas pu être chargé.",
            );
            return;
        };
        let mut changed = false;
        let mut do_export = false;
        let mut do_recipe_export = false;
        let mut do_history = false;
        let mut do_prepare_request = false;
        let mut do_prepare_render = false;
        let mut do_add_slot = false;
        let mut remove_slot_index: Option<usize> = None;
        let mut move_slot: Option<(usize, isize)> = None;
        let mut export_media_slot: Option<usize> = None;
        let mut import_media: Option<(&'static str, Option<usize>)> = None;
        let available_width = ui.available_width();
        let compact_controls = available_width < MOTION_TEMPLATE_COMPACT_CONTROLS_WIDTH;
        let compact_editor = available_width < MOTION_TEMPLATE_COMPACT_EDITOR_WIDTH;
        motion_template_catalog_controls(
            ui,
            &mut self.workspaces.motion_template_workspace.search,
            &mut self.workspaces.motion_template_workspace.category_id,
            &categories,
            &mut import_media,
            compact_controls,
        );
        if self.workspaces.motion_template_workspace.category_id == "multi-tool-pipeline" {
            self.workspaces.motion_template_workspace.catalog_mode = "specialized".to_owned();
        } else if !self
            .workspaces
            .motion_template_workspace
            .category_id
            .is_empty()
            && self.workspaces.motion_template_workspace.catalog_mode == "specialized"
        {
            self.workspaces.motion_template_workspace.catalog_mode = "motion".to_owned();
        }
        let query = self
            .workspaces
            .motion_template_workspace
            .search
            .trim()
            .to_lowercase();
        let category_id = self
            .workspaces
            .motion_template_workspace
            .category_id
            .clone();
        let pipeline_count = all_templates
            .iter()
            .filter(|item| item.get("pipeline").is_some_and(Value::is_object))
            .count();
        let classic_count = all_templates.len().saturating_sub(pipeline_count);
        if compact_controls {
            ui.vertical(|ui| {
                ui.selectable_value(
                    &mut self.workspaces.motion_template_workspace.catalog_mode,
                    "motion".to_owned(),
                    format!("Templates Motion classiques · {classic_count}"),
                );
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.workspaces.motion_template_workspace.catalog_mode,
                        "specialized".to_owned(),
                        format!("Chaînes multi-outils · {pipeline_count}"),
                    );
                    ui.selectable_value(
                        &mut self.workspaces.motion_template_workspace.catalog_mode,
                        "all".to_owned(),
                        format!("Tout · {}", all_templates.len()),
                    );
                });
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(
                    &mut self.workspaces.motion_template_workspace.catalog_mode,
                    "motion".to_owned(),
                    format!("Templates Motion classiques · {classic_count}"),
                );
                ui.selectable_value(
                    &mut self.workspaces.motion_template_workspace.catalog_mode,
                    "specialized".to_owned(),
                    format!("Chaînes multi-outils · {pipeline_count}"),
                );
                ui.selectable_value(
                    &mut self.workspaces.motion_template_workspace.catalog_mode,
                    "all".to_owned(),
                    format!("Tout · {}", all_templates.len()),
                );
            });
        }
        let active_catalog_mode = self
            .workspaces
            .motion_template_workspace
            .catalog_mode
            .clone();
        if compact_controls {
            changed |= motion_template_picker(
                ui,
                &all_templates,
                draft,
                &category_id,
                &active_catalog_mode,
                &query,
                &mut self.workspaces.motion_template_workspace.error,
                true,
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                changed |= motion_template_picker(
                    ui,
                    &all_templates,
                    draft,
                    &category_id,
                    &active_catalog_mode,
                    &query,
                    &mut self.workspaces.motion_template_workspace.error,
                    false,
                );
            });
        }
        if let Ok(template) = crate::motion_templates::template(&draft.template_id) {
            ui.label(
                template
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            let motion_profile = template
                .get("motionProfile")
                .and_then(|value| value.get("label"))
                .and_then(Value::as_str)
                .unwrap_or("Profil non renseigné");
            ui.small(format!(
                "Mouvement {} · profil {} · transition {} · effet {} · disposition {}",
                template
                    .get("motion")
                    .and_then(Value::as_str)
                    .unwrap_or("—"),
                motion_profile,
                template
                    .get("transition")
                    .and_then(Value::as_str)
                    .unwrap_or("—"),
                template
                    .get("effect")
                    .and_then(Value::as_str)
                    .unwrap_or("—"),
                template
                    .get("layout")
                    .and_then(Value::as_str)
                    .unwrap_or("—")
            ));
            if let Some(automation) = template.get("automation") {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(format!(
                        "Automatisation · {} · {}",
                        automation
                            .get("label")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        automation
                            .get("level")
                            .and_then(Value::as_str)
                            .unwrap_or("direct")
                    ));
                    ui.label(
                        automation
                            .get("shortDescription")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                    );
                    ui.small(format!(
                        "Déclencheur : {} · série {} · {} action(s) manuelle(s) estimée(s)",
                        automation
                            .get("trigger")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        if automation
                            .get("batchable")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                        {
                            "prête"
                        } else {
                            "guidée"
                        },
                        automation
                            .get("estimatedManualActions")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                    let sections = [
                        ("inputs", "Entrées"),
                        ("outputs", "Sorties automatiques"),
                        ("parameters", "Paramètres"),
                    ];
                    if compact_controls {
                        for (key, heading) in sections {
                            ui.strong(heading);
                            for item in automation
                                .get(key)
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                            {
                                ui.label(format!("• {item}"));
                            }
                        }
                    } else {
                        ui.columns(3, |columns| {
                            for (column, (key, heading)) in sections.into_iter().enumerate() {
                                columns[column].vertical(|ui| {
                                    ui.strong(heading);
                                    for item in automation
                                        .get(key)
                                        .and_then(Value::as_array)
                                        .into_iter()
                                        .flatten()
                                        .filter_map(Value::as_str)
                                    {
                                        ui.label(format!("• {item}"));
                                    }
                                });
                            }
                        });
                    }
                });
            }
            if let Some(pipeline) = template.get("pipeline") {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(
                        pipeline
                            .get("label")
                            .and_then(Value::as_str)
                            .unwrap_or("Chaîne multi-outils"),
                    );
                    ui.label(
                        pipeline
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                    );
                    for (index, stage) in pipeline
                        .get("stages")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{:02}. {} · {} -> {} · {}",
                                    index + 1,
                                    stage
                                        .get("label")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Outil"),
                                    stage
                                        .get("role")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Rôle non renseigné"),
                                    stage
                                        .get("output")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Sortie non renseignée"),
                                    if stage.get("activation").and_then(Value::as_str)
                                        == Some("toujours")
                                    {
                                        "toujours actif"
                                    } else {
                                        "selon module"
                                    }
                                ))
                                .small(),
                            )
                            .wrap(),
                        );
                    }
                    let warning_color = crate::ui_theme::warning(ui);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new("La chaîne décrit les outils et sorties attendus; chaque moteur spécialisé doit être précontrôlé séparément avant exécution.")
                                .color(warning_color),
                        )
                        .wrap(),
                    );
                });
            }
        }
        ui.columns(if compact_editor { 1 } else { 2 }, |columns| {
            columns[0].group(|ui| {
                ui.heading("Réglages de production");
                ui.label("Titre");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.title)
                            .id(egui::Id::new("motion-template-title"))
                            .char_limit(160)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                let mut duration = draft.duration_seconds;
                if ui
                    .add(egui::Slider::new(&mut duration, 5..=180).text("Durée · secondes"))
                    .changed()
                {
                    match draft.set_duration(duration) {
                        Ok(()) => changed = true,
                        Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("motion-template-format")
                        .selected_text(&draft.format)
                        .show_ui(ui, |ui| {
                            for option in ["9:16", "16:9"] {
                                changed |= ui
                                    .selectable_value(&mut draft.format, option.to_owned(), option)
                                    .changed();
                            }
                        });
                    egui::ComboBox::from_id_salt("motion-template-image-mode")
                        .selected_text(if draft.image_mode == "fixed-cadence" {
                            "Storyboard · 2 images/s"
                        } else {
                            "Images fournies"
                        })
                        .show_ui(ui, |ui| {
                            for (value, label) in [
                                ("fixed-cadence", "2 images/s"),
                                ("provided-images", "Images fournies"),
                            ] {
                                if ui
                                    .selectable_label(draft.image_mode == value, label)
                                    .clicked()
                                    && draft.image_mode != value
                                {
                                    match draft.set_image_mode(value) {
                                        Ok(()) => changed = true,
                                        Err(error) => {
                                            self.workspaces.motion_template_workspace.error =
                                                Some(error)
                                        }
                                    }
                                }
                            }
                        });
                });
                egui::ComboBox::from_id_salt("motion-template-bg-mode")
                    .selected_text(if draft.background_mode == "video" {
                        "Fond vidéo"
                    } else {
                        "Série d’images"
                    })
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(
                                &mut draft.background_mode,
                                "image-series".to_owned(),
                                "Série d’images",
                            )
                            .changed();
                        changed |= ui
                            .selectable_value(
                                &mut draft.background_mode,
                                "video".to_owned(),
                                "Fond vidéo",
                            )
                            .changed();
                    });
                changed |= ui
                    .checkbox(&mut draft.show_subtitles, "Afficher le sous-titre")
                    .changed();
                ui.label("Sous-titre");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.subtitle)
                            .id(egui::Id::new("motion-template-subtitle"))
                            .char_limit(600)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                ui.horizontal(|ui| {
                    ui.label("Accent");
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut draft.accent)
                                .id(egui::Id::new("motion-template-accent"))
                                .desired_width(100.0),
                        )
                        .changed();
                    ui.label("Fond");
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut draft.background)
                                .id(egui::Id::new("motion-template-background"))
                                .desired_width(100.0),
                        )
                        .changed();
                });
                ui.label("Texte d’automatisation");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.automation_text)
                            .id(egui::Id::new("motion-template-automation-text"))
                            .char_limit(180)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                if compact_editor {
                    ui.horizontal(|ui| {
                        ui.label("Repère");
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut draft.automation_anchor)
                                    .id(egui::Id::new("motion-template-automation-anchor"))
                                    .char_limit(180)
                                    .desired_width(ui.available_width()),
                            )
                            .changed();
                    });
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut draft.automation_variant, 1..=3)
                                .text("Variante"),
                        )
                        .changed();
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Repère");
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut draft.automation_anchor)
                                    .id(egui::Id::new("motion-template-automation-anchor"))
                                    .char_limit(180)
                                    .desired_width(170.0),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut draft.automation_variant, 1..=3)
                                    .text("Variante"),
                            )
                            .changed();
                    });
                }
                if draft.background_mode == "video" {
                    ui.label(format!(
                        "Vidéo : {}",
                        if draft.background_video_name.is_empty() {
                            "aucune"
                        } else {
                            &draft.background_video_name
                        }
                    ));
                    changed |= ui
                        .add(
                            egui::Slider::new(
                                &mut draft.background_video_duration_seconds,
                                0.0..=180.0,
                            )
                            .text("Durée · secondes"),
                        )
                        .changed();
                }
                if !draft.voice_name.is_empty() {
                    ui.label(format!("Audio : {}", draft.voice_name));
                }
            });
            let storyboard_column_index = if compact_editor { 0 } else { 1 };
            columns[storyboard_column_index].group(|ui| {
                let compact_slot_controls =
                    compact_editor || ui.available_width() < MOTION_TEMPLATE_COMPACT_SLOT_WIDTH;
                ui.heading(format!("Storyboard · {} emplacement(s)", draft.slots.len()));
                ui.small(if draft.image_mode == "fixed-cadence" {
                    format!(
                        "{} images requises pour {} s, à 2 images par seconde.",
                        draft.duration_seconds * 2,
                        draft.duration_seconds
                    )
                } else {
                    "Les images fournies sont réparties sur la durée.".to_owned()
                });
                let image_mode = draft.image_mode.clone();
                if image_mode == "provided-images"
                    && ui.button("Ajouter un emplacement image").clicked()
                {
                    do_add_slot = true;
                }
                let total_slots = draft.slots.len();
                egui::ScrollArea::vertical()
                    .max_height(370.0)
                    .show(ui, |ui| {
                        for (slot_index, slot) in draft.slots.iter_mut().enumerate() {
                            let caption_id =
                                egui::Id::new(("motion-template-slot-caption", slot.id.clone()));
                            if compact_slot_controls {
                                ui.vertical(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(format!("{:03} · {}", slot.index, slot.role));
                                        if slot.media_name.is_empty() {
                                            ui.colored_label(
                                                crate::ui_theme::warning(ui),
                                                "image manquante",
                                            );
                                        } else {
                                            ui.add(egui::Label::new(&slot.media_name).wrap());
                                        }
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        motion_template_slot_actions(
                                            ui,
                                            slot,
                                            slot_index,
                                            total_slots,
                                            &image_mode,
                                            &mut changed,
                                            &mut import_media,
                                            &mut export_media_slot,
                                            &mut move_slot,
                                            &mut remove_slot_index,
                                        );
                                    });
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(&mut slot.caption)
                                                .id(caption_id)
                                                .char_limit(240)
                                                .hint_text("Légende de cette image")
                                                .desired_width(f32::INFINITY),
                                        )
                                        .changed();
                                });
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("{:03} · {}", slot.index, slot.role));
                                    if slot.media_name.is_empty() {
                                        ui.colored_label(
                                            crate::ui_theme::warning(ui),
                                            "image manquante",
                                        );
                                    } else {
                                        ui.add(egui::Label::new(&slot.media_name).wrap());
                                    }
                                    motion_template_slot_actions(
                                        ui,
                                        slot,
                                        slot_index,
                                        total_slots,
                                        &image_mode,
                                        &mut changed,
                                        &mut import_media,
                                        &mut export_media_slot,
                                        &mut move_slot,
                                        &mut remove_slot_index,
                                    );
                                });
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut slot.caption)
                                            .id(caption_id)
                                            .char_limit(240)
                                            .hint_text("Légende de cette image")
                                            .desired_width(f32::INFINITY),
                                    )
                                    .changed();
                            }
                        }
                    });
            });
        });
        match draft.preflight() {
            Ok(preflight) => {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.strong(if preflight.ready {
                        "Précontrôle local · prêt"
                    } else {
                        "Précontrôle local · à compléter"
                    });
                    let video_ready = draft.background_mode == "video"
                        && !draft.background_video_asset_id.is_empty()
                        && draft.background_video_duration_seconds > 0.0;
                    let image_summary = if video_ready {
                        format!(
                            "Fond vidéo fourni · images facultatives · {} s · 30 fps",
                            draft.duration_seconds
                        )
                    } else if draft.image_mode == "provided-images" {
                        format!(
                            "{} image(s) fournie(s) · durée répartie · {} s · 30 fps",
                            preflight.supplied_image_count, draft.duration_seconds
                        )
                    } else {
                        format!(
                            "{} image(s) reçue(s) · cible {} · 30 fps",
                            preflight.supplied_image_count, preflight.expected_image_count
                        )
                    };
                    ui.label(image_summary);
                    for blocker in preflight.blockers {
                        ui.colored_label(crate::ui_theme::error(ui), blocker);
                    }
                    for warning in preflight.warnings {
                        ui.colored_label(crate::ui_theme::warning(ui), warning);
                    }
                });
            }
            Err(error) => {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        };
        let local_render_ready = draft.preflight().is_ok_and(|preflight| preflight.ready);
        if ui
            .add_enabled(
                local_render_ready,
                egui::Button::new("Créer la demande v1 et précontrôler HyperFrames"),
            )
            .clicked()
        {
            do_prepare_request = true;
        }
        if let Some(preflight) = &self.workspaces.motion_template_workspace.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.strong("Précontrôle moteur terminé");
                ui.label(format!(
                    "{} · {} × {} · {} s",
                    preflight
                        .get("templateName")
                        .and_then(Value::as_str)
                        .unwrap_or("Template"),
                    preflight.get("width").and_then(Value::as_u64).unwrap_or(0),
                    preflight.get("height").and_then(Value::as_u64).unwrap_or(0),
                    preflight
                        .get("durationSeconds")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if let Some(disk) = preflight.get("disk") {
                    ui.small(format!(
                        "Espace : {} Mio libres · estimation {} Mio",
                        disk.get("availableMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        disk.get("requiredFreeMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                }
                if ui.button("Préparer le plan de rendu allowlisté…").clicked() {
                    do_prepare_render = true;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le manifeste").clicked() {
                match draft.manifest() {
                    Ok(manifest) => ui
                        .ctx()
                        .copy_text(serde_json::to_string_pretty(&manifest).unwrap_or_default()),
                    Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
                }
            }
            if ui
                .button("Enregistrer le manifeste dans les résultats")
                .clicked()
            {
                do_export = true;
            }
            if ui.button("Copier la recette d’automatisation").clicked() {
                match draft.automation_recipe() {
                    Ok(recipe) => ui
                        .ctx()
                        .copy_text(serde_json::to_string_pretty(&recipe).unwrap_or_default()),
                    Err(error) => self.workspaces.motion_template_workspace.error = Some(error),
                }
            }
            if ui
                .button("Enregistrer la recette dans les résultats")
                .clicked()
            {
                do_recipe_export = true;
            }
            if ui.button("Historique Motion >").clicked() {
                do_history = true;
            }
        });
        draft.updated_at = format!(
            "unix-ms:{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        if changed {
            self.persist_motion_template_draft();
        }
        if do_add_slot
            && let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() {
                if let Err(error) = draft.add_provided_slot() {
                    self.workspaces.motion_template_workspace.error = Some(error);
                } else {
                    self.persist_motion_template_draft();
                }
            }
        if let Some(index) = remove_slot_index
            && let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() {
                if let Err(error) = draft.remove_provided_slot(index) {
                    self.workspaces.motion_template_workspace.error = Some(error);
                } else {
                    self.persist_motion_template_draft();
                }
            }
        if let Some((index, offset)) = move_slot
            && let Some(draft) = self.workspaces.motion_template_workspace.draft.as_mut() {
                if let Err(error) = draft.move_slot(index, offset) {
                    self.workspaces.motion_template_workspace.error = Some(error);
                } else {
                    self.persist_motion_template_draft();
                }
            }
        if let Some((kind, index)) = import_media {
            self.import_motion_template_media(kind, index, ui.ctx().clone());
        }
        if let Some(index) = export_media_slot {
            self.export_motion_template_slot_media(index, ui.ctx().clone());
        }
        if do_export {
            self.export_motion_template_manifest();
        }
        if do_recipe_export {
            self.export_motion_template_recipe();
        }
        if do_prepare_request {
            self.prepare_motion_template_request();
        }
        if do_prepare_render {
            self.prepare_motion_template_render_action();
        }
        if do_history {
            self.shell.screen = Screen::Home;
            self.shell.operations_search = "motion".to_owned();
            self.refresh_operations();
            super::home_dashboard_ui::request_unified_zone_focus(
                ui.ctx(),
                super::home_dashboard_ui::UnifiedZone::Operations,
            );
        }
        let motion_artifacts = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id && artifact.tool_id == "motion"
            })
            .cloned()
            .collect::<Vec<_>>();
        if !motion_artifacts.is_empty() {
            ui.add_space(8.0);
            ui.heading(format!(
                "Résultats Motion consultables · {}",
                motion_artifacts.len()
            ));
            for artifact in motion_artifacts {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    self.module_artifact_actions(ui, &artifact);
                });
            }
        }
        self.artifact_video_preview_screen(ui);
    }
}

#[cfg(test)]
mod media_import_merge_tests {
    use super::merge_motion_template_media_import;
    use crate::motion_templates::{Draft, MediaSlot};

    fn base_draft() -> Draft {
        Draft {
            version: 1,
            template_id: "test-template".to_owned(),
            title: "Titre de base".to_owned(),
            duration_seconds: 30,
            format: "16:9".to_owned(),
            image_mode: "fixed-cadence".to_owned(),
            background_mode: "solid".to_owned(),
            background_video_asset_id: String::new(),
            background_video_name: String::new(),
            background_video_duration_seconds: 0.0,
            show_subtitles: false,
            subtitle: String::new(),
            accent: "#ffffff".to_owned(),
            background: "#000000".to_owned(),
            slots: vec![MediaSlot {
                id: "slot-1".to_owned(),
                index: 0,
                role: "image".to_owned(),
                caption: "Légende".to_owned(),
                media_id: String::new(),
                media_name: String::new(),
                width: 0,
                height: 0,
                aspect_ratio: 0.0,
                crop_mode: "cover".to_owned(),
            }],
            voice_asset_id: String::new(),
            voice_name: String::new(),
            automation_text: String::new(),
            automation_anchor: "center".to_owned(),
            automation_variant: 1,
            updated_at: "base-time".to_owned(),
        }
    }

    #[test]
    fn import_merges_media_without_replacing_edits_made_while_worker_ran() {
        let base = base_draft();
        let mut imported = base.clone();
        imported.slots[0].media_id = "media-imported".to_owned();
        imported.slots[0].media_name = "image.png".to_owned();
        imported.slots[0].width = 640;
        imported.slots[0].height = 480;
        imported.slots[0].aspect_ratio = 4.0 / 3.0;
        imported.updated_at = "import-time".to_owned();
        let mut current = base.clone();
        current.title = "Titre modifié pendant l’import".to_owned();
        current.updated_at = "edit-time".to_owned();

        let conflict = merge_motion_template_media_import(&mut current, &base, &imported);

        assert!(conflict.is_none());
        assert_eq!(current.title, "Titre modifié pendant l’import");
        assert_eq!(current.slots[0].media_id, "media-imported");
        assert_eq!(current.updated_at, "edit-time");
    }

    #[test]
    fn import_does_not_overwrite_a_media_slot_changed_while_worker_ran() {
        let base = base_draft();
        let mut imported = base.clone();
        imported.slots[0].media_id = "media-imported".to_owned();
        let mut current = base.clone();
        current.slots[0].media_id = "media-user-edit".to_owned();

        let conflict = merge_motion_template_media_import(&mut current, &base, &imported);

        assert!(conflict.is_some());
        assert_eq!(current.slots[0].media_id, "media-user-edit");
    }
}
