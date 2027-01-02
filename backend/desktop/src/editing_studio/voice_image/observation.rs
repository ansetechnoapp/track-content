//! Preuve 3 : un regard sans le texte décrit l'image ; Rust confronte au contrat.
//!
//! Les vignettes sont mélangées et codées : celui qui décrit ne sait pas quelle phrase il voit,
//! donc il ne peut pas recopier ce qui était prévu.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::placement::screen_spans;
use super::words::{brand_of_term, stem_set, term_present};
use super::{RepresentationMode as Mode, VoiceImageContract, VoiceImageFinding, requires_visual};
use crate::editing_studio::{Composition, ScriptVisualDocument, ScriptVisualPassage};
use crate::text_normalize::normalize_text;

/// L'image a le temps de se poser après le mot déclencheur.
const SETTLE_US: i64 = 400_000;
/// Second regard : l'animation est terminée, l'image suivante n'est pas encore là.
const BEFORE_END_US: i64 = 300_000;
/// En dessous, les deux regards montreraient la même chose.
const MIN_VIEW_GAP_US: i64 = 700_000;
/// Au plus quatre instants : la planche reste lisible.
pub const MAX_VIEWS: i64 = 4;

/// Ce que l'observateur déclare voir sur une vignette.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct SeenTile {
    pub code: String,
    pub objects: Vec<String>,
    pub action: String,
    pub logos: Vec<String>,
    pub text: Vec<String>,
}

impl SeenTile {
    pub fn is_blank(&self) -> bool {
        self.objects.is_empty()
            && self.logos.is_empty()
            && self.text.is_empty()
            && self.action.trim().is_empty()
    }
}

/// Avis « cette image illustre-t-elle cette phrase ? », rendu après la description.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct FitVerdict {
    /// `yes | partial | no`
    pub fits: String,
    #[serde(default)]
    pub why: String,
}

/// Vignette d'une capture ; le code est le seul repère visible.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct TileRef {
    pub code: String,
    pub passage_id: String,
    pub views_us: Vec<i64>,
    pub signature: String,
    pub contract_hash: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Observation {
    pub passage_id: String,
    pub signature: String,
    pub contract_hash: String,
    pub viewer: String,
    /// Vrai quand l'observateur n'est pas l'agent qui monte.
    pub independent: bool,
    pub seen: SeenTile,
    pub verdict: Option<FitVerdict>,
}

fn digest(parts: &[String]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())
}

pub fn contract_hash(contract: &VoiceImageContract) -> String {
    let mut parts = vec![format!("{:?}", contract.mode), contract.shown.clone()];
    parts.extend(contract.must_show.iter().cloned());
    digest(&parts)
}

/// Empreinte de ce qui est à l'écran pendant la phrase : change si l'image, son cadrage
/// temporel ou le texte dit changent ; les sous-titres et l'audio n'y entrent pas.
pub fn passage_signature(composition: &Composition, passage: &ScriptVisualPassage) -> String {
    let start = passage.start_us.unwrap_or(0);
    let end = passage.end_us.unwrap_or(start);
    let tenths = |us: i64| us / 100_000;
    let mut parts = vec![normalize_text(&passage.text), tenths(end - start).to_string()];
    for span in screen_spans(composition) {
        if span.start_us < end && start < span.end_us {
            let from = span.start_us.max(start);
            parts.push(format!(
                "{}|{}|{}|{}",
                if span.sha256.is_empty() { &span.path } else { span.sha256 },
                tenths(from - start),
                tenths(span.end_us.min(end) - start),
                tenths(span.source_in_us + from - span.start_us),
            ));
        }
    }
    if passage.contract.mode == Mode::Typography {
        for clip in &composition.text_clips {
            if clip.start_us < end && start < clip.start_us + clip.duration_us {
                parts.push(clip.text.clone());
            }
        }
    }
    digest(&parts)
}

/// Instants regardés : répartis sur toute la phrase, dont un juste après le mot déclencheur.
/// Une animation montre et retire ses éléments avec la voix : un ou deux instants
/// accuseraient à tort ce qui passe au milieu.
fn look_at_us(passage: &ScriptVisualPassage) -> Option<Vec<i64>> {
    let (start, end) = (passage.start_us?, passage.end_us?);
    let first = (start + SETTLE_US).min(start + (end - start) / 2);
    let last = (end - BEFORE_END_US).max(first);
    let steps = ((last - first) / MIN_VIEW_GAP_US).min(MAX_VIEWS - 1);
    let mut views: Vec<i64> = (0..=steps)
        .map(|index| first + (last - first) * index / steps.max(1))
        .collect();
    let trigger = normalize_text(&passage.contract.trigger_word);
    let on_word = passage
        .word_cues
        .iter()
        .find(|cue| !trigger.is_empty() && normalize_text(&cue.text) == trigger)
        .and_then(|cue| cue.start_us)
        .map(|at| (at + SETTLE_US).clamp(first, last));
    // Le mot déclencheur remplace l'instant voisin ; la fin de phrase reste toujours vue.
    let before_end = views.len().saturating_sub(1);
    if let Some(at) = on_word
        && let Some(nearest) = views[..before_end]
            .iter_mut()
            .min_by_key(|view| (**view - at).abs())
    {
        *nearest = at;
    }
    views.sort_unstable();
    views.dedup();
    Some(views)
}

/// Une continuation reprend l'image déjà regardée : elle n'est pas observée deux fois.
fn is_observed(passage: &ScriptVisualPassage) -> bool {
    requires_visual(passage) && passage.contract.mode != Mode::Continuation
}

/// Vignettes à regarder, dans un ordre sans rapport avec la voix.
pub fn plan_tiles(
    document: &ScriptVisualDocument,
    composition: &Composition,
    known: &[Observation],
    seed: &str,
) -> Vec<TileRef> {
    let mut tiles: Vec<TileRef> = document
        .passages
        .iter()
        .filter(|passage| is_observed(passage))
        .filter(|passage| observation_problem(passage, composition, known).is_some())
        .filter_map(|passage| {
            Some(TileRef {
                code: String::new(),
                passage_id: passage.passage_id.clone(),
                views_us: look_at_us(passage)?,
                signature: passage_signature(composition, passage),
                contract_hash: contract_hash(&passage.contract),
            })
        })
        .collect();
    tiles.sort_by_key(|tile| digest(&[seed.to_owned(), tile.passage_id.clone()]));
    for (index, tile) in tiles.iter_mut().enumerate() {
        tile.code = format!("V{:03}", index + 1);
    }
    tiles
}

/// Éléments du contrat que l'observateur n'a pas reconnus.
pub fn missing_terms(contract: &VoiceImageContract, seen: &SeenTile) -> Vec<String> {
    let logos = stem_set(seen.logos.iter().map(String::as_str));
    let pictured = stem_set(
        seen.objects
            .iter()
            .map(String::as_str)
            .chain([seen.action.as_str()])
            .chain(seen.logos.iter().map(String::as_str)),
    );
    let mut everything = stem_set(seen.text.iter().map(String::as_str));
    everything.extend(pictured.iter().cloned());
    if !logos.is_empty() {
        everything.insert("logo".to_owned());
    }
    let words_count = matches!(
        contract.mode,
        Mode::DataDiagram | Mode::Typography | Mode::BrandOrUi
    );
    let recognized = |variant: &str| {
        let has_digit = variant.chars().any(|c| c.is_ascii_digit());
        // Un nom écrit sur une carte n'est ni un logo, ni un camion.
        let brand_drawn =
            brand_of_term(variant).is_none_or(|brand| term_present(brand.display_name, &logos));
        let words = if words_count || has_digit || brand_of_term(variant).is_some() {
            &everything
        } else {
            &pictured
        };
        // « ≠ », « = » : un signe seul n'a pas de mot, il se compare tel quel.
        let sign = variant.trim();
        let sign_read = !sign.is_empty()
            && !sign.chars().any(char::is_alphanumeric)
            && seen.text.iter().chain(&seen.objects).any(|text| text.contains(sign));
        sign_read || (brand_drawn && term_present(variant, words))
    };
    contract
        .must_show
        .iter()
        .filter(|term| !term.split('|').any(recognized))
        .cloned()
        .collect()
}

fn observation_problem(
    passage: &ScriptVisualPassage,
    composition: &Composition,
    observations: &[Observation],
) -> Option<(&'static str, String)> {
    let Some(observation) = observations
        .iter()
        .find(|observation| observation.passage_id == passage.passage_id)
    else {
        return Some(("NOT_LOOKED_AT", "aucun regard sur l'image montée.".to_owned()));
    };
    if observation.signature != passage_signature(composition, passage)
        || observation.contract_hash != contract_hash(&passage.contract)
    {
        return Some(("LOOK_OUTDATED", "l'image ou le contrat a changé depuis le regard.".to_owned()));
    }
    let missing = missing_terms(&passage.contract, &observation.seen);
    if !missing.is_empty() {
        let seen = &observation.seen;
        return Some((
            "NOT_RECOGNIZED",
            format!(
                "attendu « {} », vu « {} ».",
                missing.join(", "),
                seen.objects
                    .iter()
                    .chain(&seen.logos)
                    .chain(&seen.text)
                    .take(6)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    observation
        .verdict
        .as_ref()
        .filter(|verdict| verdict.fits == "no")
        .map(|verdict| ("UNRELATED_TO_VOICE", verdict.why.clone()))
}

pub fn check_observations(
    document: &ScriptVisualDocument,
    composition: &Composition,
    observations: &[Observation],
) -> Vec<VoiceImageFinding> {
    document
        .passages
        .iter()
        .filter(|passage| is_observed(passage))
        .filter_map(|passage| {
            observation_problem(passage, composition, observations)
                .map(|(code, message)| VoiceImageFinding::on(passage, code, message))
        })
        .collect()
}

/// Associe les descriptions reçues aux phrases ; toutes les vignettes doivent être décrites.
pub fn bind_descriptions(
    tiles: &[TileRef],
    seen: Vec<SeenTile>,
    viewer: &str,
    independent: bool,
) -> Result<Vec<Observation>, String> {
    let mut by_code: HashMap<String, SeenTile> = HashMap::new();
    for tile in seen {
        if tile.is_blank() {
            return Err(format!("La vignette {} est décrite vide.", tile.code));
        }
        let code = tile.code.trim().to_uppercase();
        if by_code.insert(code.clone(), tile).is_some() {
            return Err(format!("La vignette {code} est décrite deux fois."));
        }
    }
    let missing: Vec<&str> = tiles
        .iter()
        .map(|tile| tile.code.as_str())
        .filter(|code| !by_code.contains_key(*code))
        .collect();
    if !missing.is_empty() {
        return Err(format!("Vignettes non décrites : {}.", missing.join(", ")));
    }
    if by_code.len() != tiles.len() {
        return Err("Des vignettes décrites n'appartiennent pas à cette capture.".to_owned());
    }
    Ok(tiles
        .iter()
        .filter_map(|tile| {
            let mut seen = by_code.remove(&tile.code)?;
            seen.code.clone_from(&tile.code);
            Some(Observation {
                passage_id: tile.passage_id.clone(),
                signature: tile.signature.clone(),
                contract_hash: tile.contract_hash.clone(),
                viewer: viewer.to_owned(),
                independent,
                seen,
                verdict: None,
            })
        })
        .collect())
}
