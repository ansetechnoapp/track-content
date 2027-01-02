//! Preuve 2 : le média prévu pour une phrase est à l'écran pendant cette phrase.
//!
//! On compare le fichier réellement monté, pas une étiquette : une étiquette se recopie.

use std::collections::{HashMap, HashSet};

use super::{RepresentationMode as Mode, VoiceImageFinding, requires_visual};
use crate::editing_studio::{
    AudioClipKind, Composition, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualPassage,
    ScriptVisualPlacementReviewState,
};

const SAMPLES: [i64; 5] = [10, 30, 50, 70, 90];
const MIN_SAMPLES_COVERED: usize = 3;
const MAX_PASSAGES_PER_STILL: usize = 2;
const BACKWARD_RUN: usize = 6;
/// Respiration normale entre deux phrases. Au-delà, des mots sont prononcés sans image déclarée.
const MAX_UNDECLARED_VOICE_US: i64 = 4_000_000;
/// Une seule image pour plus long que cela n'illustre plus ce qui est dit.
const MAX_PASSAGE_US: i64 = 20_000_000;

/// Un clip visible de la timeline, avec son média.
pub struct ScreenSpan<'a> {
    pub clip_id: &'a str,
    pub sha256: &'a str,
    pub path: String,
    pub start_us: i64,
    pub end_us: i64,
    pub source_in_us: i64,
    pub still: bool,
}

fn normalized_path(path: &str) -> String {
    path.trim().to_lowercase().replace('\\', "/")
}

/// Identité d'un média pour lui-même : empreinte si connue, chemin sinon.
fn media_key(sha256: &str, path: &str) -> String {
    if sha256.trim().is_empty() {
        normalized_path(path)
    } else {
        sha256.trim().to_lowercase()
    }
}

pub fn screen_spans(composition: &Composition) -> Vec<ScreenSpan<'_>> {
    let visible_tracks: HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|track| track.visible)
        .map(|track| track.track_id.as_str())
        .collect();
    let images = composition
        .image_clips
        .iter()
        .map(|c| (&c.clip_id, &c.asset_id, &c.track_id, c.start_us, c.duration_us, 0, true));
    let videos = composition.video_clips.iter().map(|c| {
        (&c.clip_id, &c.asset_id, &c.track_id, c.start_us, c.duration_us, c.source_in_us, false)
    });
    let mut spans: Vec<ScreenSpan<'_>> = images
        .chain(videos)
        .filter(|(clip_id, _, track_id, ..)| {
            visible_tracks.contains(track_id.as_str())
                && !composition.disabled_clip_ids.contains(clip_id.as_str())
        })
        .filter_map(|(clip_id, asset_id, _, start_us, duration_us, source_in_us, still)| {
            let asset = composition.assets.iter().find(|a| &a.asset_id == asset_id)?;
            Some(ScreenSpan {
                clip_id,
                sha256: &asset.sha256,
                path: normalized_path(&asset.path),
                start_us,
                end_us: start_us + duration_us.max(0),
                source_in_us,
                still,
            })
        })
        .collect();
    spans.sort_by_key(|span| span.start_us);
    spans
}

/// Médias reliés à la phrase, par placement ou directement.
fn planned_media<'a>(
    document: &'a ScriptVisualDocument,
    passage: &ScriptVisualPassage,
) -> Vec<&'a ScriptVisualCandidate> {
    let placed: HashSet<&str> = document
        .placements
        .iter()
        .filter(|placement| {
            placement.review_state != ScriptVisualPlacementReviewState::Reserved
                && placement.passage_ids.contains(&passage.passage_id)
        })
        .map(|placement| placement.candidate_id.as_str())
        .collect();
    document
        .candidates
        .iter()
        .filter(|candidate| {
            placed.contains(candidate.candidate_id.as_str())
                || candidate.passage_ids.contains(&passage.passage_id)
        })
        .filter(|candidate| {
            !candidate.is_working_card
                && (!candidate.media_path.trim().is_empty() || candidate.linked_clip_id.is_some())
        })
        .collect()
}

fn shows(span: &ScreenSpan<'_>, candidate: &ScriptVisualCandidate) -> bool {
    let sha = candidate.media_sha256.trim();
    candidate.linked_clip_id.as_deref() == Some(span.clip_id)
        || (!sha.is_empty() && sha.eq_ignore_ascii_case(span.sha256))
        || (!candidate.media_path.trim().is_empty()
            && normalized_path(&candidate.media_path) == span.path)
}

pub fn check_placement(
    document: &ScriptVisualDocument,
    composition: &Composition,
) -> Vec<VoiceImageFinding> {
    let spans = screen_spans(composition);
    let mut findings = Vec::new();
    let mut previous: Vec<&ScriptVisualCandidate> = Vec::new();
    let mut still_uses: HashMap<String, usize> = HashMap::new();
    for passage in document.passages.iter().filter(|p| requires_visual(p)) {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            findings.push(VoiceImageFinding::on(
                passage,
                "PASSAGE_NOT_TIMED",
                "la phrase n'est pas calée sur la voix.",
            ));
            continue;
        };
        let continuation = passage.contract.mode == Mode::Continuation;
        let planned = if continuation {
            previous.clone()
        } else {
            planned_media(document, passage)
        };
        let samples: Vec<i64> = SAMPLES
            .iter()
            .map(|percent| start + (end - start) * percent / 100)
            .collect();
        if planned.is_empty() {
            let native_text = passage.contract.mode == Mode::Typography
                && samples.iter().filter(|at| text_on_screen(composition, **at)).count()
                    >= MIN_SAMPLES_COVERED;
            if !native_text {
                findings.push(VoiceImageFinding::on(
                    passage,
                    "MEDIA_NOT_LINKED",
                    "aucun média n'est relié à cette phrase.",
                ));
            }
            continue;
        }
        let covered = samples
            .iter()
            .filter(|at| {
                spans.iter().any(|span| {
                    span.start_us <= **at
                        && **at < span.end_us
                        && planned.iter().any(|candidate| shows(span, candidate))
                })
            })
            .count();
        if covered < MIN_SAMPLES_COVERED {
            let on_screen = spans
                .iter()
                .find(|span| span.start_us <= samples[2] && samples[2] < span.end_us)
                .and_then(|span| span.path.rsplit('/').next())
                .unwrap_or("rien")
                .to_owned();
            findings.push(VoiceImageFinding::on(
                passage,
                "PLANNED_MEDIA_NOT_ON_SCREEN",
                format!(
                    "prévu « {} », à l'écran « {on_screen} ». Si une personne a changé l'image dans le Studio, relie ce nouveau média à la phrase ; ne défais pas sa retouche.",
                    planned[0].title
                ),
            ));
        }
        if !continuation {
            let stills: HashSet<String> = spans
                .iter()
                .filter(|span| span.still && span.start_us <= samples[2] && samples[2] < span.end_us)
                .map(|span| media_key(span.sha256, &span.path))
                .collect();
            for still in stills {
                let uses = still_uses.entry(still).or_default();
                *uses += 1;
                if *uses > MAX_PASSAGES_PER_STILL {
                    findings.push(VoiceImageFinding::on(
                        passage,
                        "STILL_REUSED",
                        "la même image fixe sert à plus de deux phrases.",
                    ));
                }
            }
            previous = planned;
        }
    }
    check_backward_fill(&spans, &mut findings);
    check_voice_declared(document, composition, &mut findings);
    findings
}

/// Toute la voix est découpée en phrases : sinon il suffirait d'en déclarer trois pour passer.
fn check_voice_declared(
    document: &ScriptVisualDocument,
    composition: &Composition,
    findings: &mut Vec<VoiceImageFinding>,
) {
    let mut declared: Vec<(i64, i64)> = Vec::new();
    for passage in &document.passages {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            continue;
        };
        if requires_visual(passage) && end - start > MAX_PASSAGE_US {
            findings.push(VoiceImageFinding::on(
                passage,
                "PASSAGE_TOO_LONG",
                format!("{} s pour une seule image : découpe par phrase.", (end - start) / 1_000_000),
            ));
        }
        declared.push((start, end));
    }
    declared.sort_unstable();
    for voice in composition.audio_clips.iter().filter(|clip| {
        clip.kind == AudioClipKind::Voiceover
            && !composition.disabled_clip_ids.contains(&clip.clip_id)
            && !composition
                .tracks
                .iter()
                .any(|track| track.track_id == clip.track_id && track.muted)
    }) {
        let voice_end = voice.start_us + voice.duration_us.max(0);
        let mut covered_until = voice.start_us;
        for (start, end) in declared.iter().copied().chain([(voice_end, voice_end)]) {
            let gap_end = start.min(voice_end);
            if gap_end - covered_until > MAX_UNDECLARED_VOICE_US {
                findings.push(VoiceImageFinding {
                    start_us: Some(covered_until),
                    ..VoiceImageFinding::global(
                        "VOICE_NOT_DECLARED",
                        format!(
                            "{} s de voix sans phrase déclarée. Ajoute les phrases, ou un passage `breathing` pour un vrai silence.",
                            (gap_end - covered_until) / 1_000_000
                        ),
                    )
                });
            }
            covered_until = covered_until.max(end);
        }
    }
}

fn text_on_screen(composition: &Composition, at_us: i64) -> bool {
    composition.text_clips.iter().any(|clip| {
        clip.start_us <= at_us
            && at_us < clip.start_us + clip.duration_us
            && !composition.disabled_clip_ids.contains(&clip.clip_id)
            && composition.tracks.iter().any(|track| {
                track.track_id == clip.track_id
                    && track.visible
                    && !super::sheet::is_caption_track(&track.name)
            })
    })
}

/// `carte_26, carte_25, … carte_1` : les images sont reposées à rebours pour remplir la durée.
fn check_backward_fill(spans: &[ScreenSpan<'_>], findings: &mut Vec<VoiceImageFinding>) {
    let mut families: HashMap<String, (i64, usize)> = HashMap::new();
    for span in spans.iter().filter(|span| span.still) {
        let Some((family, number)) = numbered_family(&span.path) else {
            continue;
        };
        let entry = families.entry(family).or_insert((number, 1));
        entry.1 = if number == entry.0 - 1 { entry.1 + 1 } else { 1 };
        entry.0 = number;
        if entry.1 == BACKWARD_RUN {
            findings.push(VoiceImageFinding {
                start_us: Some(span.start_us),
                ..VoiceImageFinding::global(
                    "BACKWARD_FILE_ORDER",
                    "des images numérotées sont posées à rebours : remplissage sans lien avec la voix.",
                )
            });
        }
    }
}

fn numbered_family(path: &str) -> Option<(String, i64)> {
    let stem = path.rsplit_once('.').map_or(path, |(stem, _)| stem);
    let digits_from = stem.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |at| {
        at + stem[at..].chars().next().map_or(1, char::len_utf8)
    });
    let number = stem[digits_from..].parse().ok()?;
    Some((stem[..digits_from].to_owned(), number))
}
