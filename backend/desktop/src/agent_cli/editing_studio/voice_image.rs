//! Commandes `editing-studio voice-image *` : vérifier que l'écran montre ce que la voix dit.

use serde::Deserialize;
use serde_json::json;

use super::storyboard::{flag_value, resolve_effective_composition_id};
use super::{MAX_REQUEST_BYTES, read_json};
use crate::agent_cli::print_json;
use crate::editing_studio::storyboard::sheet::storyboard_cache_dir;
use crate::editing_studio::voice_image::{
    contract::check_contracts,
    observation::{
        Observation, SeenTile, TileRef, bind_descriptions, check_observations, plan_tiles,
    },
    placement::check_placement,
    sheet::{BlindTile, render_tiles, save_pages},
    store::VoiceImageStore,
    viewer,
};
use crate::editing_studio::{Composition, ScriptVisualDocument, StudioStore};
use crate::vision_missions::policy::resolve_effective_policy;
use crate::vision_missions::quota::VisionQuotaState;

pub const COMMANDS: &[&str] = &[
    "editing-studio voice-image check <project-id> [--composition-id <id>]",
    "editing-studio voice-image look <project-id> [--composition-id <id>]",
    "editing-studio voice-image capture <project-id> [--composition-id <id>]",
    "editing-studio voice-image observe <request.json>",
];

/// Description faite par l'agent quand le regard gratuit n'est pas disponible.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObserveRequest {
    project_id: String,
    #[serde(default)]
    composition_id: Option<String>,
    capture_id: String,
    viewer: String,
    tiles: Vec<SeenTile>,
}

struct Montage {
    project_id: String,
    document: ScriptVisualDocument,
    composition: Composition,
    store: VoiceImageStore,
}

pub fn handle(args: &[String]) -> Result<(), String> {
    match args {
        [cmd, project_id, rest @ ..] if cmd == "check" => check(&open(project_id, rest)?),
        [cmd, project_id, rest @ ..] if cmd == "look" => look(open(project_id, rest)?),
        [cmd, project_id, rest @ ..] if cmd == "capture" => capture(&open(project_id, rest)?),
        [cmd, request_path] if cmd == "observe" => observe(request_path),
        _ => Err(format!(
            "Usage: editing-studio voice-image <check|look|capture|observe>. Commandes:\n{}",
            COMMANDS.join("\n")
        )),
    }
}

fn open(project_id: &str, args: &[String]) -> Result<Montage, String> {
    open_montage(project_id, flag_value(args, "--composition-id").as_deref())
}

fn open_montage(project_id: &str, composition_id: Option<&str>) -> Result<Montage, String> {
    let composition_id = resolve_effective_composition_id(project_id, composition_id)?;
    let studio = StudioStore::open()?;
    let composition = super::timeline::find_composition(&studio, project_id, &composition_id)?;
    let document = studio
        .load_script_visual_document_for_composition(project_id, Some(&composition_id))?
        .unwrap_or_else(|| {
            ScriptVisualDocument::new_for_composition(project_id, Some(&composition_id))
        });
    Ok(Montage {
        project_id: project_id.to_owned(),
        document,
        composition,
        store: VoiceImageStore::open()?,
    })
}

impl Montage {
    fn observations(&self) -> Result<Vec<Observation>, String> {
        self.store
            .observations(&self.project_id, &self.composition.composition_id)
    }

    /// Rend les vignettes à regarder. Les deux premières preuves doivent déjà tenir.
    fn blind_tiles(&self) -> Result<(String, Vec<TileRef>, Vec<BlindTile>), String> {
        let mut blocking = check_contracts(&self.document);
        if blocking.is_empty() {
            blocking = check_placement(&self.document, &self.composition);
        }
        if !blocking.is_empty() {
            return Err(format!(
                "Regard inutile avant correction. {}",
                crate::editing_studio::voice_image::summarize(&blocking)
            ));
        }
        let capture_id = uuid::Uuid::new_v4().to_string();
        let tiles = plan_tiles(
            &self.document,
            &self.composition,
            &self.observations()?,
            &capture_id,
        );
        let images = render_tiles(&self.document, &self.composition, &tiles);
        if images.len() != tiles.len() {
            return Err("Une vignette n'a pas pu être rendue.".to_owned());
        }
        Ok((capture_id, tiles, images))
    }

    fn report(&self) -> Result<serde_json::Value, String> {
        let observations = self.observations()?;
        let contract = check_contracts(&self.document);
        let placement = check_placement(&self.document, &self.composition);
        let seen = check_observations(&self.document, &self.composition, &observations);
        // Sans phrase, il n'y a rien à comparer : ce n'est pas une réussite.
        let comparable = !self.document.passages.is_empty();
        Ok(json!({
            "schema_version": super::SCHEMA_VERSION,
            "project_id": self.project_id,
            "composition_id": self.composition.composition_id,
            "document_revision": self.document.revision,
            "passed": contract.is_empty() && placement.is_empty() && seen.is_empty(),
            "contract": { "passed": contract.is_empty(), "findings": contract },
            "on_screen": { "passed": comparable && placement.is_empty(), "findings": placement },
            "seen": {
                "passed": comparable && seen.is_empty(),
                "independent": !observations.is_empty() && observations.iter().all(|o| o.independent),
                "findings": seen,
            },
        }))
    }
}

fn check(montage: &Montage) -> Result<(), String> {
    print_json(&montage.report()?)
}

fn capture(montage: &Montage) -> Result<(), String> {
    let (capture_id, tiles, images) = montage.blind_tiles()?;
    let directory = storyboard_cache_dir(&montage.project_id)
        .join("voice-image")
        .join(&capture_id);
    let pages = save_pages(&images, &directory)?;
    montage.store.save_capture(
        &capture_id,
        &montage.project_id,
        &montage.composition.composition_id,
        &tiles,
    )?;
    print_json(&json!({
        "capture_id": capture_id,
        "tile_count": tiles.len(),
        "pages": pages,
        "next": "Ouvre chaque planche, décris ce que tu vois vraiment (codes mélangés), puis `editing-studio voice-image observe <request.json>` avec project_id, capture_id, viewer et tiles[{code, objects, action, logos, text}].",
    }))
}

fn look(mut montage: Montage) -> Result<(), String> {
    let policy = resolve_effective_policy(
        montage.store.database(),
        Some(montage.project_id.as_str()),
        None,
    )
    .map_err(|e| e.message)?;
    if !policy.gemini_api_consent {
        return Err("CONSENT_REQUIRED: l'accord d'envoi à l'API Gemini gratuite n'est pas donné (Paramètres / File Cloud). Utilise `voice-image capture` puis `observe`.".to_owned());
    }
    let (_, tiles, images) = montage.blind_tiles()?;
    if !tiles.is_empty() {
        let mut quota = VisionQuotaState::load_default();
        let (seen, model) = viewer::describe(&images, &policy, &mut quota)?;
        let mut observations = bind_descriptions(&tiles, seen, &model, true)?;
        viewer::judge(&montage.document, &mut observations, &policy, &mut quota)?;
        montage.store.save_observations(
            &montage.project_id,
            &montage.composition.composition_id,
            &observations,
        )?;
    }
    print_json(&montage.report()?)
}

fn observe(request_path: &str) -> Result<(), String> {
    let request: ObserveRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.viewer.trim().is_empty() {
        return Err("`viewer` doit nommer qui a regardé les planches.".to_owned());
    }
    let mut montage = open_montage(&request.project_id, request.composition_id.as_deref())?;
    let composition_id = montage.composition.composition_id.clone();
    let tiles =
        montage
            .store
            .capture_tiles(&request.capture_id, &request.project_id, &composition_id)?;
    let observations = bind_descriptions(&tiles, request.tiles, request.viewer.trim(), false)?;
    montage
        .store
        .save_observations(&request.project_id, &composition_id, &observations)?;
    print_json(&montage.report()?)
}
