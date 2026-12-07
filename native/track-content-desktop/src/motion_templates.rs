use crate::storage::{ArtifactRecord, Database, NativeProjectSummary, OperationRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::io::Read;
use std::path::PathBuf;

const CATALOG_JSON: &str = include_str!("../resources/motion-template-catalog.v1.json");
const MAX_SLOTS: usize = 360;

pub fn catalog() -> Result<Value, String> {
    serde_json::from_str(CATALOG_JSON)
        .map_err(|error| format!("Catalogue Motion HyperFrames invalide : {error}"))
}

pub fn templates() -> Result<Vec<Value>, String> {
    catalog()?
        .get("templates")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "Le catalogue Motion HyperFrames ne contient pas de templates.".to_owned())
}

pub fn template(template_id: &str) -> Result<Value, String> {
    templates()?
        .into_iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(template_id))
        .ok_or_else(|| format!("Template Motion inconnu : {template_id}."))
}

fn fixed_cadence_image_count(catalog: &Value, duration_seconds: u32) -> usize {
    catalog
        .get("images_per_second")
        .and_then(Value::as_u64)
        .unwrap_or(2)
        .max(1) as usize
        * duration_seconds as usize
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub version: u32,
    pub template_id: String,
    pub title: String,
    pub duration_seconds: u32,
    pub format: String,
    pub image_mode: String,
    pub background_mode: String,
    pub background_video_asset_id: String,
    pub background_video_name: String,
    pub background_video_duration_seconds: f64,
    pub show_subtitles: bool,
    pub subtitle: String,
    pub accent: String,
    pub background: String,
    pub slots: Vec<MediaSlot>,
    pub voice_asset_id: String,
    pub voice_name: String,
    pub automation_text: String,
    pub automation_anchor: String,
    pub automation_variant: u8,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MediaSlot {
    pub id: String,
    pub index: usize,
    pub role: String,
    pub caption: String,
    pub media_id: String,
    pub media_name: String,
    pub width: u32,
    pub height: u32,
    pub aspect_ratio: f64,
    pub crop_mode: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Preflight {
    pub ready: bool,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
    pub expected_image_count: usize,
    pub supplied_image_count: usize,
}

impl Draft {
    pub fn create(
        template_id: &str,
        duration_seconds: u32,
        image_mode: &str,
        provided_count: usize,
    ) -> Result<Self, String> {
        let catalog = catalog()?;
        let template = template(template_id)?;
        let minimum = catalog
            .get("minimum_duration_seconds")
            .and_then(Value::as_u64)
            .unwrap_or(5) as u32;
        let maximum = catalog
            .get("maximum_duration_seconds")
            .and_then(Value::as_u64)
            .unwrap_or(180) as u32;
        if !(minimum..=maximum).contains(&duration_seconds) {
            return Err(format!(
                "La durée doit être comprise entre {minimum} et {maximum} secondes."
            ));
        }
        if !["fixed-cadence", "provided-images"].contains(&image_mode) {
            return Err("Mode image Motion invalide.".to_owned());
        }
        let expected = fixed_cadence_image_count(&catalog, duration_seconds);
        let count = if image_mode == "provided-images" {
            provided_count.clamp(1, MAX_SLOTS)
        } else {
            expected
        };
        let roles = template
            .get("imageRoles")
            .and_then(Value::as_array)
            .ok_or_else(|| "Le template n’a pas de rôles d’image.".to_owned())?;
        if roles.is_empty() {
            return Err("Le template ne définit aucun rôle d’image.".to_owned());
        }
        let template_name = template
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Motion");
        let mut draft = Self {
            version: catalog
                .get("template_version")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32,
            template_id: template_id.to_owned(),
            title: template_name.to_owned(),
            duration_seconds,
            format: "9:16".to_owned(),
            image_mode: image_mode.to_owned(),
            background_mode: "image-series".to_owned(),
            background_video_asset_id: String::new(),
            background_video_name: String::new(),
            background_video_duration_seconds: 0.0,
            show_subtitles: true,
            subtitle: String::new(),
            accent: template
                .get("defaultAccent")
                .and_then(Value::as_str)
                .unwrap_or("#FFFFFF")
                .to_owned(),
            background: template
                .get("defaultBackground")
                .and_then(Value::as_str)
                .unwrap_or("#101820")
                .to_owned(),
            slots: Vec::with_capacity(count),
            voice_asset_id: String::new(),
            voice_name: String::new(),
            automation_text: String::new(),
            automation_anchor: String::new(),
            automation_variant: 1,
            updated_at: now_iso(),
        };
        for index in 0..count {
            draft.slots.push(MediaSlot {
                id: format!("{}-slot-{:03}", template_id, index + 1),
                index: index + 1,
                role: roles[index % roles.len()]
                    .as_str()
                    .unwrap_or("Image")
                    .to_owned(),
                caption: String::new(),
                media_id: String::new(),
                media_name: String::new(),
                width: 0,
                height: 0,
                aspect_ratio: 0.0,
                crop_mode: "cover".to_owned(),
            });
        }
        Ok(draft)
    }

    fn background_video_ready(&self) -> bool {
        self.background_mode == "video"
            && !self.background_video_asset_id.is_empty()
            && self.background_video_duration_seconds > 0.0
    }

    pub fn validate(&self) -> Result<(), String> {
        let document = catalog()?;
        let version = document
            .get("template_version")
            .and_then(Value::as_u64)
            .unwrap_or(0) as u32;
        if self.version != version {
            return Err(format!(
                "Version du brouillon Motion {} incompatible avec la version du catalogue {version}.",
                self.version
            ));
        }
        let minimum = document
            .get("minimum_duration_seconds")
            .and_then(Value::as_u64)
            .unwrap_or(5) as u32;
        let maximum = document
            .get("maximum_duration_seconds")
            .and_then(Value::as_u64)
            .unwrap_or(180) as u32;
        if !(minimum..=maximum).contains(&self.duration_seconds) {
            return Err(format!(
                "La durée Motion doit être comprise entre {minimum} et {maximum} secondes."
            ));
        }
        if !["9:16", "16:9"].contains(&self.format.as_str()) {
            return Err("Format vidéo Motion invalide.".to_owned());
        }
        if !["fixed-cadence", "provided-images"].contains(&self.image_mode.as_str()) {
            return Err("Mode d’images Motion invalide.".to_owned());
        }
        if !["image-series", "video"].contains(&self.background_mode.as_str()) {
            return Err("Mode de fond Motion invalide.".to_owned());
        }
        if self.title.trim().is_empty() || self.title.chars().count() > 160 {
            return Err("Le titre Motion doit contenir de 1 à 160 caractères.".to_owned());
        }
        if self.subtitle.chars().count() > 600
            || self.automation_text.chars().count() > 180
            || self.automation_anchor.chars().count() > 180
        {
            return Err("Un texte du brouillon Motion dépasse la longueur autorisée.".to_owned());
        }
        if self.automation_variant == 0 || self.automation_variant > 3 {
            return Err("La variante d’automatisation doit être comprise entre 1 et 3.".to_owned());
        }
        if !valid_hex(&self.accent) || !valid_hex(&self.background) {
            return Err("Les couleurs Motion doivent être au format #RRGGBB.".to_owned());
        }
        let selected = template(&self.template_id)?;
        if self.slots.is_empty() || self.slots.len() > MAX_SLOTS {
            return Err(format!(
                "Le storyboard doit contenir de 1 à {MAX_SLOTS} emplacements."
            ));
        }
        let roles = selected
            .get("imageRoles")
            .and_then(Value::as_array)
            .filter(|roles| !roles.is_empty())
            .ok_or_else(|| "Les rôles du template Motion sont invalides.".to_owned())?;
        for (index, slot) in self.slots.iter().enumerate() {
            if slot.index != index + 1 {
                return Err("Les emplacements image doivent être ordonnés sans trou.".to_owned());
            }
            if slot.role.trim().is_empty()
                || slot.role.chars().count() > 100
                || slot.caption.chars().count() > 240
                || slot.media_name.chars().count() > 180
                || slot.media_id.chars().count() > 180
            {
                return Err(format!(
                    "Le contenu de l’emplacement image {} est invalide.",
                    index + 1
                ));
            }
            if !["cover", "contain"].contains(&slot.crop_mode.as_str()) {
                return Err(format!(
                    "Mode de recadrage invalide pour l’image {}.",
                    index + 1
                ));
            }
            if !roles
                .iter()
                .any(|role| role.as_str() == Some(slot.role.as_str()))
            {
                return Err(format!("Rôle invalide pour l’image {}.", index + 1));
            }
        }
        if self.image_mode == "fixed-cadence" {
            let expected = fixed_cadence_image_count(&document, self.duration_seconds);
            if self.slots.len() != expected {
                return Err(format!(
                    "Le mode storyboard fixe requiert {expected} images pour {} secondes.",
                    self.duration_seconds
                ));
            }
        }
        Ok(())
    }

    pub fn preflight(&self) -> Result<Preflight, String> {
        self.validate()?;
        let document = catalog()?;
        let expected = fixed_cadence_image_count(&document, self.duration_seconds);
        let supplied = self
            .slots
            .iter()
            .filter(|slot| !slot.media_id.is_empty())
            .count();
        let video_ready = self.background_video_ready();
        let mut blockers = Vec::new();
        let mut warnings = Vec::new();
        if self.background_mode == "video" && !video_ready {
            blockers.push("Fournissez une vidéo de fond vérifiée et sa durée.".to_owned());
        }
        if !video_ready && supplied == 0 {
            blockers.push("Fournissez au moins une image pour le rendu.".to_owned());
        }
        if self.image_mode == "fixed-cadence" && !video_ready && supplied != expected {
            blockers.push(format!(
                "{} image(s) manquante(s) pour le storyboard de {} secondes.",
                expected.saturating_sub(supplied),
                self.duration_seconds
            ));
        }
        if self.template_id == "audio-centered-cards" && self.voice_asset_id.is_empty() {
            blockers.push("Ajoutez un fichier audio ou une narration pour ce template.".to_owned());
        }
        if self.template_id == "audio-centered-cards"
            && !self
                .slots
                .iter()
                .any(|slot| !slot.caption.trim().is_empty())
        {
            blockers.push("Ajoutez un texte sur au moins une carte audio.".to_owned());
        }
        if self.show_subtitles && self.subtitle.trim().is_empty() {
            warnings.push("Le sous-titre est activé mais aucun texte n’est renseigné.".to_owned());
        }
        if self.image_mode == "provided-images" && supplied > 0 && supplied < self.slots.len() {
            warnings.push(format!(
                "{} emplacement(s) image vide(s) seront remplacés par le traitement du template.",
                self.slots.len() - supplied
            ));
        }
        Ok(Preflight {
            ready: blockers.is_empty(),
            blockers,
            warnings,
            expected_image_count: if video_ready {
                0
            } else if self.image_mode == "provided-images" {
                supplied
            } else {
                expected
            },
            supplied_image_count: supplied,
        })
    }

    pub fn switch_template(&mut self, template_id: &str) -> Result<(), String> {
        let previous = self.clone();
        let next_template = template(template_id)?;
        let previous_template = template(&previous.template_id)?;
        let preserve_title =
            previous_template.get("name").and_then(Value::as_str) == Some(previous.title.as_str());
        let next_mode = next_template
            .get("defaultImageMode")
            .and_then(Value::as_str)
            .unwrap_or(&previous.image_mode);
        let kept: Vec<MediaSlot> = if next_mode == "provided-images" {
            previous
                .slots
                .iter()
                .filter(|slot| !slot.media_id.is_empty())
                .cloned()
                .collect()
        } else {
            previous.slots.clone()
        };
        let count = if next_mode == "provided-images" {
            kept.len().max(1)
        } else {
            previous.duration_seconds as usize * 2
        };
        let mut next = Self::create(template_id, previous.duration_seconds, next_mode, count)?;
        let mut slots = next.slots;
        for (index, existing) in kept.into_iter().take(slots.len()).enumerate() {
            let slot = &mut slots[index];
            slot.caption = existing.caption;
            slot.media_id = existing.media_id;
            slot.media_name = existing.media_name;
            slot.width = existing.width;
            slot.height = existing.height;
            slot.aspect_ratio = existing.aspect_ratio;
            slot.crop_mode = existing.crop_mode;
        }
        next.slots = slots;
        if !preserve_title {
            next.title = previous.title;
        }
        next.format = previous.format;
        next.background_mode = previous.background_mode;
        next.background_video_asset_id = previous.background_video_asset_id;
        next.background_video_name = previous.background_video_name;
        next.background_video_duration_seconds = previous.background_video_duration_seconds;
        next.show_subtitles = previous.show_subtitles;
        next.subtitle = previous.subtitle;
        next.accent = previous.accent;
        next.background = previous.background;
        next.voice_asset_id = previous.voice_asset_id;
        next.voice_name = previous.voice_name;
        next.automation_text = previous.automation_text;
        next.automation_anchor = previous.automation_anchor;
        next.automation_variant = previous.automation_variant;
        next.updated_at = now_iso();
        *self = next;
        Ok(())
    }

    pub fn set_duration(&mut self, duration_seconds: u32) -> Result<(), String> {
        let next = Self::create(
            &self.template_id,
            duration_seconds,
            &self.image_mode,
            self.slots.len(),
        )?;
        let mut slots = next.slots;
        for (index, existing) in self.slots.iter().take(slots.len()).enumerate() {
            slots[index].caption = existing.caption.clone();
            slots[index].media_id = existing.media_id.clone();
            slots[index].media_name = existing.media_name.clone();
            slots[index].width = existing.width;
            slots[index].height = existing.height;
            slots[index].aspect_ratio = existing.aspect_ratio;
            slots[index].crop_mode = existing.crop_mode.clone();
        }
        self.duration_seconds = duration_seconds;
        self.slots = slots;
        self.updated_at = now_iso();
        Ok(())
    }

    pub fn add_provided_slot(&mut self) -> Result<(), String> {
        if self.image_mode != "provided-images" {
            return Err(
                "Les emplacements se modifient uniquement en mode Images fournies.".to_owned(),
            );
        }
        if self.slots.len() >= MAX_SLOTS {
            return Err(format!("Le storyboard est limité à {MAX_SLOTS} images."));
        }
        let selected_template = template(&self.template_id)?;
        let roles = selected_template
            .get("imageRoles")
            .and_then(Value::as_array)
            .filter(|roles| !roles.is_empty())
            .ok_or_else(|| "Le template ne définit aucun rôle d’image.".to_owned())?;
        let index = self.slots.len() + 1;
        self.slots.push(MediaSlot {
            id: format!(
                "{}-slot-{:03}-{}",
                self.template_id,
                index,
                uuid::Uuid::new_v4().simple()
            ),
            index,
            role: roles[(index - 1) % roles.len()]
                .as_str()
                .unwrap_or("Image")
                .to_owned(),
            caption: String::new(),
            media_id: String::new(),
            media_name: String::new(),
            width: 0,
            height: 0,
            aspect_ratio: 0.0,
            crop_mode: "cover".to_owned(),
        });
        self.updated_at = now_iso();
        Ok(())
    }

    pub fn remove_provided_slot(&mut self, index: usize) -> Result<(), String> {
        if self.image_mode != "provided-images" {
            return Err(
                "Un storyboard à cadence fixe doit conserver tous ses emplacements.".to_owned(),
            );
        }
        if self.slots.len() <= 1 {
            return Err("Conservez au moins une image dans le storyboard.".to_owned());
        }
        if index >= self.slots.len() {
            return Err("Emplacement image introuvable.".to_owned());
        }
        self.slots.remove(index);
        for (position, slot) in self.slots.iter_mut().enumerate() {
            slot.index = position + 1;
        }
        self.updated_at = now_iso();
        Ok(())
    }

    pub fn move_slot(&mut self, index: usize, offset: isize) -> Result<(), String> {
        let destination = index as isize + offset;
        if index >= self.slots.len() || !(0..self.slots.len() as isize).contains(&destination) {
            return Err("Le déplacement sortirait des limites du storyboard.".to_owned());
        }
        self.slots.swap(index, destination as usize);
        for (position, slot) in self.slots.iter_mut().enumerate() {
            slot.index = position + 1;
        }
        self.updated_at = now_iso();
        Ok(())
    }

    pub fn set_image_mode(&mut self, image_mode: &str) -> Result<(), String> {
        if !["fixed-cadence", "provided-images"].contains(&image_mode) {
            return Err("Mode d’images Motion invalide.".to_owned());
        }
        let previous = self.clone();
        let current = previous.slots.clone();
        let mut next = Self::create(
            &self.template_id,
            self.duration_seconds,
            image_mode,
            current
                .iter()
                .filter(|slot| !slot.media_id.is_empty())
                .count()
                .max(1),
        )?;
        let retained: Vec<&MediaSlot> = if image_mode == "provided-images" {
            current
                .iter()
                .filter(|slot| !slot.media_id.is_empty())
                .collect()
        } else {
            current.iter().collect()
        };
        for (index, existing) in retained.into_iter().take(next.slots.len()).enumerate() {
            next.slots[index].caption = existing.caption.clone();
            next.slots[index].media_id = existing.media_id.clone();
            next.slots[index].media_name = existing.media_name.clone();
            next.slots[index].width = existing.width;
            next.slots[index].height = existing.height;
            next.slots[index].aspect_ratio = existing.aspect_ratio;
            next.slots[index].crop_mode = existing.crop_mode.clone();
        }
        next.title = previous.title;
        next.format = previous.format;
        next.background_mode = previous.background_mode;
        next.background_video_asset_id = previous.background_video_asset_id;
        next.background_video_name = previous.background_video_name;
        next.background_video_duration_seconds = previous.background_video_duration_seconds;
        next.show_subtitles = previous.show_subtitles;
        next.subtitle = previous.subtitle;
        next.accent = previous.accent;
        next.background = previous.background;
        next.voice_asset_id = previous.voice_asset_id;
        next.voice_name = previous.voice_name;
        next.automation_text = previous.automation_text;
        next.automation_anchor = previous.automation_anchor;
        next.automation_variant = previous.automation_variant;
        *self = next;
        Ok(())
    }

    pub fn manifest(&self) -> Result<Value, String> {
        self.validate()?;
        let document = catalog()?;
        let template = template(&self.template_id)?;
        let fixed_cadence_expected = fixed_cadence_image_count(&document, self.duration_seconds);
        Ok(json!({
            "version": self.version, "templateId": self.template_id,
            "templateName": template.get("name"), "format": self.format,
            "dimensions": if self.format == "16:9" { json!({"width":1920,"height":1080}) } else { json!({"width":1080,"height":1920}) },
            "fps": 30, "imageMode": self.image_mode, "durationSeconds": self.duration_seconds,
            "expectedImageCount": if self.image_mode == "provided-images" {
                self.slots
                    .iter()
                    .filter(|slot| !slot.media_id.is_empty())
                    .count()
            } else {
                fixed_cadence_expected
            },
            "title": self.title, "showSubtitles": self.show_subtitles, "subtitle": self.subtitle,
            "accent": self.accent, "background": self.background, "backgroundMode": self.background_mode,
            "backgroundVideoAssetId": self.background_video_asset_id, "backgroundVideoName": self.background_video_name,
            "backgroundVideoDurationSeconds": self.background_video_duration_seconds,
            "slots": self.slots, "voiceAssetId": self.voice_asset_id, "voiceName": self.voice_name,
            "automationText": self.automation_text, "automationAnchor": self.automation_anchor,
            "automationVariant": self.automation_variant, "automation": template.get("automation"),
            "pipeline": template.get("pipeline"), "exportedAt": now_iso()
        }))
    }

    pub fn automation_recipe(&self) -> Result<Value, String> {
        self.validate()?;
        let template = template(&self.template_id)?;
        Ok(json!({
            "version": 1,
            "templateId": self.template_id,
            "templateName": template.get("name"),
            "title": self.title,
            "format": self.format,
            "automation": template.get("automation"),
            "pipeline": template.get("pipeline"),
            "values": {"text": self.automation_text, "anchor": self.automation_anchor, "variant": self.automation_variant},
            "sourceManifest": "motion-template-manifest.json",
            "generatedAt": now_iso()
        }))
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRequest {
    pub schema_version: u32,
    pub project_id: String,
    pub expected_revision: i64,
    pub draft: Draft,
}

#[derive(Clone, Debug)]
pub struct SavedOutputs {
    pub operation: OperationRecord,
    pub artifact: ArtifactRecord,
    pub result_dir: PathBuf,
}

pub fn load_draft(project_id: &str) -> Result<(NativeProjectSummary, Draft), String> {
    let database = Database::open()?;
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le project_id natif {project_id} n’existe pas."))?;
    let draft = match database.setting_text(&format!("motion-template-draft:{project_id}"))? {
        Some(raw) => serde_json::from_str::<Draft>(&raw)
            .map_err(|error| format!("Brouillon Motion HyperFrames invalide : {error}"))?,
        None => {
            let first = templates()?
                .first()
                .cloned()
                .ok_or_else(|| "Le catalogue Motion est vide.".to_owned())?;
            Draft::create(
                first.get("id").and_then(Value::as_str).unwrap_or_default(),
                30,
                "fixed-cadence",
                1,
            )?
        }
    };
    draft.validate()?;
    Ok((project, draft))
}

pub fn validate_export_request(
    request: &ExportRequest,
) -> Result<(NativeProjectSummary, Preflight), String> {
    if request.schema_version != 1 {
        return Err("schema_version Motion HyperFrames doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let (project, _) = load_draft(&request.project_id)?;
    if project.current_revision != request.expected_revision {
        return Err(format!(
            "Révision Motion périmée : attendue {}, actuelle {}.",
            request.expected_revision, project.current_revision
        ));
    }
    request.draft.validate()?;
    let preflight = request.draft.preflight()?;
    Ok((project, preflight))
}

pub fn read_export_request(path: &str) -> Result<ExportRequest, String> {
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de lire la demande Motion HyperFrames : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > 4 * 1024 * 1024
    {
        return Err(
            "La demande Motion HyperFrames doit être un fichier JSON ordinaire de 4 Mio au plus."
                .to_owned(),
        );
    }
    let raw = std::fs::read(path)
        .map_err(|error| format!("Impossible d’ouvrir la demande Motion HyperFrames : {error}"))?;
    let request: ExportRequest = serde_json::from_slice(&raw)
        .map_err(|error| format!("Demande Motion HyperFrames JSON invalide : {error}"))?;
    validate_export_request(&request)?;
    Ok(request)
}

pub fn save_outputs(request: &ExportRequest) -> Result<SavedOutputs, String> {
    let (project, _) = validate_export_request(request)?;
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let project_hash = format!("{:x}", sha2::Sha256::digest(request.project_id.as_bytes()));
    let operation_id = format!("motion-template-export-{}", uuid::Uuid::new_v4().simple());
    let result_dir = desktop_root
        .join("artifacts")
        .join("motion-templates")
        .join(&project_hash[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir).map_err(|error| {
        format!("Impossible de préparer les résultats Motion HyperFrames : {error}")
    })?;
    let manifest = request.draft.manifest()?;
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| format!("Manifeste Motion invalide : {error}"))?;
    let path = result_dir.join("motion-template-manifest.json");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| {
            use std::io::Write;
            file.write_all(&bytes).and_then(|_| file.sync_all())
        })
        .map_err(|error| {
            format!(
                "Impossible d’écrire le manifeste Motion dans {} : {error}",
                path.display()
            )
        })?;
    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let artifact = ArtifactRecord {
        artifact_id: format!("{operation_id}-manifest"),
        project_id: request.project_id.clone(),
        tool_id: "motion".to_owned(),
        kind: "manifest".to_owned(),
        name: "motion-template-manifest.json".to_owned(),
        mime_type: "application/json".to_owned(),
        storage_ref: path.display().to_string(),
        sha256: digest.clone(),
        prompt: Some(request.draft.automation_text.clone()),
        metadata: json!({"templateId":request.draft.template_id,"format":request.draft.format,"durationSeconds":request.draft.duration_seconds,"imageCount":request.draft.slots.len(),"expectedRevision":request.expected_revision}),
        created_at_ms: now,
        updated_at_ms: now,
    };
    let operation = OperationRecord {
        operation_id,
        project_id: request.project_id.clone(),
        draft_id: project.draft_id.clone(),
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action":"export-template-manifest","templateId":request.draft.template_id,"format":request.draft.format,"durationSeconds":request.draft.duration_seconds}),
        inputs: json!({"projectId":request.project_id,"expectedRevision":request.expected_revision,"imageMode":request.draft.image_mode}),
        outputs: json!({"artifactId":artifact.artifact_id,"storageRef":path.display().to_string(),"sha256":digest}),
        error: None,
        created_at_ms: now,
        started_at_ms: Some(now),
        completed_at_ms: Some(now),
        duration_ms: Some(0),
    };
    Database::open()?.save_operation_and_artifact(&operation, &artifact)
        .map_err(|error| format!("Le manifeste Motion est conservé dans {}, mais son enregistrement SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedOutputs {
        operation,
        artifact,
        result_dir,
    })
}

pub fn save_automation_recipe(request: &ExportRequest) -> Result<SavedOutputs, String> {
    let (project, _) = validate_export_request(request)?;
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les résultats Desktop ne peuvent pas être enregistrés."
                .to_owned()
        })?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let project_hash = format!("{:x}", sha2::Sha256::digest(request.project_id.as_bytes()));
    let operation_id = format!("motion-template-recipe-{}", uuid::Uuid::new_v4().simple());
    let result_dir = desktop_root
        .join("artifacts")
        .join("motion-templates")
        .join(&project_hash[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir).map_err(|error| {
        format!("Impossible de préparer la recette Motion HyperFrames : {error}")
    })?;
    let recipe = request.draft.automation_recipe()?;
    let bytes = serde_json::to_vec_pretty(&recipe)
        .map_err(|error| format!("Recette Motion invalide : {error}"))?;
    let name = format!(
        "{}-{}s-automation.json",
        request.draft.template_id, request.draft.duration_seconds
    );
    let path = result_dir.join(&name);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| {
            use std::io::Write;
            file.write_all(&bytes).and_then(|_| file.sync_all())
        })
        .map_err(|error| {
            format!(
                "Impossible d’écrire la recette Motion dans {} : {error}",
                path.display()
            )
        })?;
    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let artifact = ArtifactRecord {
        artifact_id: format!("{operation_id}-automation"),
        project_id: request.project_id.clone(),
        tool_id: "motion".to_owned(),
        kind: "json".to_owned(),
        name,
        mime_type: "application/json".to_owned(),
        storage_ref: path.display().to_string(),
        sha256: digest.clone(),
        prompt: Some(request.draft.automation_text.clone()),
        metadata: json!({"templateId":request.draft.template_id,"automationMode":recipe.pointer("/automation/mode"),"batchable":recipe.pointer("/automation/batchable"),"expectedRevision":request.expected_revision}),
        created_at_ms: now,
        updated_at_ms: now,
    };
    let operation = OperationRecord {
        operation_id,
        project_id: request.project_id.clone(),
        draft_id: project.draft_id.clone(),
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action":"export-automation-recipe","templateId":request.draft.template_id,"format":request.draft.format,"durationSeconds":request.draft.duration_seconds}),
        inputs: json!({"projectId":request.project_id,"expectedRevision":request.expected_revision,"imageMode":request.draft.image_mode}),
        outputs: json!({"artifactId":artifact.artifact_id,"storageRef":path.display().to_string(),"sha256":digest}),
        error: None,
        created_at_ms: now,
        started_at_ms: Some(now),
        completed_at_ms: Some(now),
        duration_ms: Some(0),
    };
    Database::open()?.save_operation_and_artifact(&operation, &artifact)
        .map_err(|error| format!("La recette est conservée dans {}, mais son enregistrement SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedOutputs {
        operation,
        artifact,
        result_dir,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn save_render_receipt(
    project_id: &str,
    request_id: &str,
    run_id: &str,
    expected_revision: i64,
    draft_id: Option<&str>,
    receipt: &Value,
    started_at_ms: Option<i64>,
    completed_at_ms: Option<i64>,
) -> Result<String, String> {
    if receipt.get("format").and_then(Value::as_str)
        != Some("track-content-motion-template-render-v1")
        || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
        || receipt.get("requestId").and_then(Value::as_str) != Some(request_id)
        || receipt.get("expectedRevision").and_then(Value::as_i64) != Some(expected_revision)
    {
        return Err(
            "Le reçu HyperFrames ne correspond pas à la demande, au projet ou à la révision active."
                .to_owned(),
        );
    }
    if request_id.len() != 36
        || !request_id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        || run_id.is_empty()
        || !run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("Identifiant de demande ou d’exécution Motion invalide.".to_owned());
    }
    let database = Database::open()?;
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projet natif {project_id} n’existe plus."))?;
    if project.current_revision != expected_revision {
        return Err("La révision du projet a changé avant l’enregistrement du MP4.".to_owned());
    }
    let raw_draft = database
        .setting_text(&format!("motion-template-draft:{project_id}"))?
        .ok_or_else(|| {
            "Le brouillon Motion HyperFrames a disparu avant l’enregistrement du MP4.".to_owned()
        })?;
    let draft: Draft = serde_json::from_str(&raw_draft)
        .map_err(|error| format!("Brouillon Motion HyperFrames invalide : {error}"))?;
    draft.validate()?;
    let canonical_draft = serde_json::to_value(&draft).map_err(|error| error.to_string())?;
    let actual_draft_hash = format!(
        "{:x}",
        sha2::Sha256::digest(
            serde_json::to_vec(&canonical_draft).map_err(|error| error.to_string())?
        )
    );
    if receipt
        .get("draftSha256")
        .and_then(Value::as_str)
        .is_none_or(|expected| !expected.eq_ignore_ascii_case(&actual_draft_hash))
    {
        return Err("Le brouillon Motion a changé depuis la préparation de la demande; le MP4 reste conservé et doit être comparé.".to_owned());
    }
    if receipt.get("templateId").and_then(Value::as_str) != Some(draft.template_id.as_str())
        || receipt.get("durationSeconds").and_then(Value::as_u64)
            != Some(draft.duration_seconds as u64)
    {
        return Err("Le brouillon Motion a changé pendant le rendu; le MP4 est conservé et la décision doit être vérifiée.".to_owned());
    }
    let quality = receipt
        .get("quality")
        .and_then(Value::as_str)
        .ok_or_else(|| "Qualité absente du reçu Motion.".to_owned())?;
    let scale = match quality {
        "preview" => 0.5,
        "final" => 1.0,
        _ => return Err("Qualité de rendu Motion inconnue.".to_owned()),
    };
    let (base_width, base_height) = if draft.format == "16:9" {
        (1920, 1080)
    } else {
        (1080, 1920)
    };
    let expected_dimensions = (
        (base_width as f64 * scale) as u64,
        (base_height as f64 * scale) as u64,
    );
    let dimensions = (
        receipt.get("width").and_then(Value::as_u64).unwrap_or(0),
        receipt.get("height").and_then(Value::as_u64).unwrap_or(0),
    );
    if dimensions != expected_dimensions {
        return Err(
            "Les dimensions du MP4 Motion ne correspondent pas à la qualité et au format."
                .to_owned(),
        );
    }
    let file_name = receipt
        .get("fileName")
        .and_then(Value::as_str)
        .ok_or_else(|| "Nom du MP4 Motion absent du reçu.".to_owned())?;
    if std::path::Path::new(file_name).components().count() != 1
        || !file_name.to_ascii_lowercase().ends_with(".mp4")
        || receipt.get("mimeType").and_then(Value::as_str) != Some("video/mp4")
    {
        return Err("Nom ou type MIME du MP4 Motion invalide.".to_owned());
    }
    let file_path = receipt
        .get("filePath")
        .and_then(Value::as_str)
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "Chemin du MP4 Motion absent du reçu.".to_owned())?;
    let expected_sha = receipt
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| "SHA-256 du MP4 Motion invalide.".to_owned())?;
    let expected_size = receipt
        .get("sizeBytes")
        .and_then(Value::as_u64)
        .filter(|size| *size > 0)
        .ok_or_else(|| "Taille du MP4 Motion absente ou nulle.".to_owned())?;
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let desktop_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .canonicalize()
        .map_err(|error| format!("Bibliothèque Desktop inaccessible : {error}"))?;
    let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let request_dir = desktop_root
        .join("artifacts")
        .join("motion-template-renders")
        .join(&project_hash[..24])
        .join(format!("render-{request_id}"))
        .canonicalize()
        .map_err(|error| format!("Dossier du MP4 Motion introuvable : {error}"))?;
    let file_info = std::fs::symlink_metadata(&file_path)
        .map_err(|error| format!("MP4 Motion introuvable : {error}"))?;
    if file_info.file_type().is_symlink()
        || !file_info.is_file()
        || file_info.len() != expected_size
        || file_path.file_name().and_then(|name| name.to_str()) != Some(file_name)
        || file_path
            .canonicalize()
            .map_err(|error| error.to_string())?
            .parent()
            != Some(request_dir.as_path())
    {
        return Err("Le MP4 Motion est absent, a changé de taille ou se trouve hors de sa destination Desktop.".to_owned());
    }
    let mut file = std::fs::File::open(&file_path)
        .map_err(|error| format!("Impossible de vérifier le MP4 Motion : {error}"))?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture du MP4 Motion échouée : {error}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let digest = format!("{:x}", hasher.finalize());
    if !digest.eq_ignore_ascii_case(expected_sha) {
        return Err("L’empreinte SHA-256 du MP4 Motion diffère du reçu.".to_owned());
    }
    let now = completed_at_ms.unwrap_or_default();
    let artifact = ArtifactRecord {
        artifact_id: format!("motion-template-{run_id}-video"),
        project_id: project_id.to_owned(),
        tool_id: "motion".to_owned(),
        kind: "video".to_owned(),
        name: file_name.to_owned(),
        mime_type: "video/mp4".to_owned(),
        storage_ref: file_path.display().to_string(),
        sha256: digest.clone(),
        prompt: Some(draft.automation_text.clone()),
        metadata: json!({"requestId":request_id,"templateId":draft.template_id,"quality":quality,"width":dimensions.0,"height":dimensions.1,"durationSeconds":draft.duration_seconds,"expectedRevision":expected_revision}),
        created_at_ms: now,
        updated_at_ms: now,
    };
    let operation = OperationRecord {
        operation_id: format!("motion-template-render-{run_id}"),
        project_id: project_id.to_owned(),
        draft_id: draft_id.map(str::to_owned).or(project.draft_id.clone()),
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action":"render-template-video","templateId":draft.template_id,"quality":quality,"durationSeconds":draft.duration_seconds}),
        inputs: json!({"requestId":request_id,"expectedRevision":expected_revision,"imageCount":draft.slots.len()}),
        outputs: json!({"artifactId":artifact.artifact_id,"storageRef":file_path.display().to_string(),"sha256":digest,"width":dimensions.0,"height":dimensions.1}),
        error: None,
        created_at_ms: started_at_ms.unwrap_or(now),
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    let operation_id = operation.operation_id.clone();
    Database::open()?
        .save_operation_and_artifact(&operation, &artifact)
        .map_err(|error| {
            format!(
                "Le MP4 est conservé dans {}, mais l’opération n’a pas été enregistrée : {error}",
                file_path.display()
            )
        })?;
    Ok(operation_id)
}

#[derive(Clone, Debug)]
pub struct Workspace {
    pub loaded_project_id: String,
    pub expected_revision: i64,
    pub active: bool,
    pub search: String,
    pub category_id: String,
    pub catalog_mode: String,
    pub draft: Option<Draft>,
    pub quality: String,
    pub request_path: Option<PathBuf>,
    pub request_id: String,
    pub preflight: Option<Value>,
    pub registered_run_id: String,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub last_export_path: Option<PathBuf>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            loaded_project_id: String::new(),
            expected_revision: 0,
            active: false,
            search: String::new(),
            category_id: String::new(),
            catalog_mode: "motion".to_owned(),
            draft: None,
            quality: "preview".to_owned(),
            request_path: None,
            request_id: String::new(),
            preflight: None,
            registered_run_id: String::new(),
            error: None,
            notice: None,
            last_export_path: None,
        }
    }
}

fn valid_hex(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn now_iso() -> String {
    let duration = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("unix-ms:{}", duration.as_millis())
}

#[cfg(test)]
mod tests {
    use super::{Draft, catalog, templates};

    #[test]
    fn embedded_catalog_has_all_123_source_templates_and_categories() {
        let document = catalog().unwrap();
        assert_eq!(document["schema_version"], 1);
        assert_eq!(document["source"], "app/domain/motion-template-catalog.ts");
        assert_eq!(templates().unwrap().len(), 123);
        assert_eq!(document["categories"].as_array().unwrap().len(), 15);
    }

    #[test]
    fn template_switch_preserves_existing_media_captions_and_nondefault_title() {
        let mut draft = Draft::create("hooks-story-full-bleed", 8, "fixed-cadence", 1).unwrap();
        draft.title = "Projet de démonstration".to_owned();
        draft.slots[0].media_id = "media-123".to_owned();
        draft.slots[0].caption = "Plan d’ouverture".to_owned();
        draft.switch_template("explainer-vertical-modular").unwrap();
        assert_eq!(draft.title, "Projet de démonstration");
        assert_eq!(draft.slots[0].media_id, "media-123");
        assert_eq!(draft.slots[0].caption, "Plan d’ouverture");
        draft.validate().unwrap();
    }

    #[test]
    fn fixed_cadence_checks_exact_slot_count_and_preflight_requires_sources() {
        let mut draft = Draft::create("hooks-story-full-bleed", 5, "fixed-cadence", 1).unwrap();
        draft.slots.pop();
        assert!(draft.validate().unwrap_err().contains("10 images"));
        let mut draft = Draft::create("hooks-story-full-bleed", 5, "fixed-cadence", 1).unwrap();
        assert!(!draft.preflight().unwrap().ready);
        for slot in &mut draft.slots {
            slot.media_id = format!("media-{}", slot.index);
        }
        assert!(draft.preflight().unwrap().ready);
    }

    #[test]
    fn provided_image_storyboard_supports_add_remove_and_reordering_without_losing_media() {
        let mut draft =
            Draft::create("explainer-vertical-modular", 5, "provided-images", 2).unwrap();
        draft.slots[0].media_id = "media-a".to_owned();
        draft.slots[1].media_id = "media-b".to_owned();
        draft.move_slot(0, 1).unwrap();
        assert_eq!(
            draft
                .slots
                .iter()
                .map(|slot| slot.media_id.as_str())
                .collect::<Vec<_>>(),
            ["media-b", "media-a"]
        );
        draft.add_provided_slot().unwrap();
        assert_eq!(draft.slots.len(), 3);
        draft.remove_provided_slot(1).unwrap();
        assert_eq!(
            draft
                .slots
                .iter()
                .map(|slot| slot.index)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(draft.slots[0].media_id, "media-b");
        assert_eq!(draft.slots[1].media_id, "");
        draft.validate().unwrap();
    }

    #[test]
    fn automation_recipe_exports_full_template_automation_and_pipeline_metadata() {
        let mut draft =
            Draft::create("explainer-vertical-modular", 5, "provided-images", 2).unwrap();
        draft.automation_text = "Le parcours réel".to_owned();
        draft.automation_anchor = "objet central".to_owned();
        draft.automation_variant = 2;
        let recipe = draft.automation_recipe().unwrap();
        assert_eq!(recipe["templateId"], "explainer-vertical-modular");
        assert_eq!(recipe["values"]["text"], "Le parcours réel");
        assert_eq!(recipe["values"]["variant"], 2);
        assert_eq!(recipe["automation"]["inputs"].as_array().unwrap().len(), 3);
        assert!(recipe["pipeline"]["stages"].as_array().unwrap().len() >= 2);
    }
}
