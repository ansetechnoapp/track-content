//! Un projet minimal dont la voix et l'image concordent, pour les tests des étapes.

use std::path::Path;

use super::observation::{Observation, SeenTile, contract_hash, passage_signature};
use super::store::VoiceImageStore;
use super::{RepresentationMode, VoiceImageContract};
use crate::editing_studio::{ScriptVisualDocument, ScriptVisualPassage, StudioStore};
use crate::storage::Database;
use crate::text_normalize::tokenize;

pub fn contract_for(passage: &ScriptVisualPassage, index: usize) -> VoiceImageContract {
    VoiceImageContract {
        mode: RepresentationMode::LiteralSubject,
        key_idea: "Sujet de la phrase".to_owned(),
        shown: format!("Objet témoin {index} posé au centre"),
        must_show: vec![format!("objet {index}")],
        trigger_word: tokenize(&passage.text).first().cloned().unwrap_or_default(),
        rationale: String::new(),
    }
}

pub fn fill_contracts(document: &mut ScriptVisualDocument) {
    for (index, passage) in document.passages.iter_mut().enumerate() {
        passage.contract = contract_for(passage, index + 1);
    }
}

/// Relie chaque phrase au clip monté à cet instant et enregistre un regard conforme.
pub fn link_and_look(
    studio: &mut StudioStore,
    root: &Path,
    project_id: &str,
    composition_id: &str,
) -> ScriptVisualDocument {
    let composition = studio
        .list_compositions(project_id)
        .expect("compositions")
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .expect("composition");
    let mut document = studio
        .load_script_visual_document_for_composition(project_id, Some(composition_id))
        .expect("document")
        .expect("document existant");
    for passage in &document.passages {
        let middle = (passage.start_us.expect("début") + passage.end_us.expect("fin")) / 2;
        let images = composition
            .image_clips
            .iter()
            .map(|c| (&c.asset_id, c.start_us, c.duration_us));
        let videos = composition
            .video_clips
            .iter()
            .map(|c| (&c.asset_id, c.start_us, c.duration_us));
        let (asset_id, ..) = images
            .chain(videos)
            .find(|(_, start, duration)| *start <= middle && middle < start + duration)
            .expect("clip sous la phrase");
        let asset = composition.asset(asset_id).expect("média du clip");
        document.candidates.push(
            serde_json::from_value(serde_json::json!({
                "candidate_id": uuid::Uuid::new_v4().to_string(),
                "kind": "image",
                "title": "Objet témoin",
                "passage_ids": [passage.passage_id],
                "declared_use": "own_or_licensed",
                "media_path": asset.path,
                "media_sha256": asset.sha256,
                "media_width": 1920,
                "media_height": 1080,
            }))
            .expect("candidat"),
        );
    }
    studio
        .save_script_visual_document(&document)
        .expect("document relié");
    let looks: Vec<Observation> = document
        .passages
        .iter()
        .map(|passage| Observation {
            passage_id: passage.passage_id.clone(),
            signature: passage_signature(&composition, passage),
            contract_hash: contract_hash(&passage.contract),
            viewer: "test".to_owned(),
            independent: true,
            seen: SeenTile {
                objects: passage.contract.must_show.clone(),
                ..Default::default()
            },
            verdict: None,
        })
        .collect();
    VoiceImageStore::from_database(Database::open_at(root).expect("base"))
        .expect("store")
        .save_observations(project_id, composition_id, &looks)
        .expect("regards");
    document
}
