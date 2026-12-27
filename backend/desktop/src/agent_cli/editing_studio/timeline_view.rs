//! `timeline show` tranché : une plage, une piste, un clip ou un résumé au lieu de toute la
//! composition, pour qu'un agent ne charge que ce qu'il va lire.

use super::SCHEMA_VERSION;
use crate::editing_studio::Composition;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

const CLIP_LISTS: [(&str, &str); 6] = [
    ("video_clips", "video"),
    ("image_clips", "image"),
    ("text_clips", "text"),
    ("graphic_clips", "graphic"),
    ("quiz_clips", "quiz"),
    ("audio_clips", "audio"),
];
/// Champs indexés par identifiant de clip.
const CLIP_MAPS: [&str; 8] = [
    "clip_effects",
    "clip_blend_modes",
    "clip_masks",
    "clip_visual_variations",
    "clip_stage_meta",
    "clip_color_grades",
    "teaser_recipes",
    "motion_craft_recipes",
];
const LABEL_CHARS: usize = 48;
/// Au-delà, un résumé non filtré ne liste plus tout : une piste de sous-titres compte à elle seule
/// des centaines de clips.
const SUMMARY_CLIPS: usize = 16;

#[derive(Debug, Default, PartialEq)]
pub(super) struct TimelineViewOptions {
    summary: bool,
    window_us: Option<(i64, i64)>,
    track_id: Option<String>,
    clip_id: Option<String>,
    include_recipes: bool,
}

fn parse_window(value: &str) -> Result<(i64, i64), String> {
    let invalid = || {
        format!("Plage invalide : `{value}`. Attendu : --window-sec <début:fin> en secondes, ex. 12:18.5.")
    };
    let (start, end) = value.split_once(':').ok_or_else(invalid)?;
    let seconds = |raw: &str| {
        raw.trim()
            .parse::<f64>()
            .ok()
            .filter(|sec| sec.is_finite() && *sec >= 0.0)
            .map(|sec| (sec * 1_000_000.0).round() as i64)
            .ok_or_else(invalid)
    };
    let window = (seconds(start)?, seconds(end)?);
    if window.1 <= window.0 {
        return Err(invalid());
    }
    Ok(window)
}

fn to_seconds(us: i64) -> f64 {
    (us as f64 / 10_000.0).round() / 100.0
}

impl TimelineViewOptions {
    pub(super) fn parse(args: &[String]) -> Result<Self, String> {
        let mut options = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .map(|raw| raw.trim().to_owned())
                    .filter(|raw| !raw.is_empty())
                    .ok_or_else(|| format!("Option {arg} attend une valeur."))
            };
            match arg.as_str() {
                "--summary" => options.summary = true,
                "--include-recipes" => options.include_recipes = true,
                "--window-sec" => options.window_us = Some(parse_window(&value()?)?),
                "--track" => options.track_id = Some(value()?),
                "--clip" => options.clip_id = Some(value()?),
                other => {
                    return Err(format!(
                        "Option inconnue pour `timeline show` : {other}. Options valides : --summary, --window-sec <début:fin>, --track <id>, --clip <id>, --include-recipes."
                    ));
                }
            }
        }
        Ok(options)
    }

    fn filters_clips(&self) -> bool {
        self.window_us.is_some() || self.track_id.is_some() || self.clip_id.is_some()
    }

    /// Sans filtre ni résumé, la commande garde sa réponse complète d'origine.
    pub(super) fn is_full(&self) -> bool {
        !self.summary && !self.filters_clips()
    }

    fn keeps(&self, clip: &Value) -> bool {
        let start = clip["start_us"].as_i64().unwrap_or_default();
        let end = start.saturating_add(clip["duration_us"].as_i64().unwrap_or_default());
        self.window_us
            .is_none_or(|(from, to)| start < to && end > from)
            && self
                .track_id
                .as_deref()
                .is_none_or(|id| clip["track_id"].as_str() == Some(id))
            && self
                .clip_id
                .as_deref()
                .is_none_or(|id| clip["clip_id"].as_str() == Some(id))
    }

    pub(super) fn render(&self, composition: &Composition) -> Result<Value, String> {
        if let Some(track_id) = &self.track_id
            && !composition.tracks.iter().any(|track| &track.track_id == track_id)
        {
            let known: Vec<&str> = composition
                .tracks
                .iter()
                .map(|track| track.track_id.as_str())
                .collect();
            return Err(format!(
                "Piste introuvable : {track_id}. Pistes disponibles : {}.",
                known.join(", ")
            ));
        }
        if let Some(clip_id) = &self.clip_id
            && !composition.clip_exists(clip_id)
        {
            return Err(format!(
                "Clip introuvable : {clip_id}. `timeline show ... --summary` liste les clips."
            ));
        }
        let mut full = serde_json::to_value(composition).map_err(|error| error.to_string())?;
        let mut total = 0usize;
        for (field, _) in CLIP_LISTS {
            if let Some(clips) = full[field].as_array_mut() {
                total += clips.len();
                clips.retain(|clip| self.keeps(clip));
            }
        }
        let mut response = json!({
            "schema_version": SCHEMA_VERSION,
            "project_id": composition.project_id,
            "filtered": self.filters_clips(),
            "total_clips_in_composition": total,
        });
        if self.summary {
            let limit = if self.filters_clips() { usize::MAX } else { SUMMARY_CLIPS };
            response["summary"] = summarize(composition, &full, limit);
            if total > limit {
                response["hint"] = json!(
                    "clips_listed < clip_count : ajoute --track <track-id> ou --window-sec <début:fin> pour voir les autres clips."
                );
            }
            return Ok(response);
        }
        response["omitted"] = json!(self.trim_to_clips(&mut full));
        response["composition"] = full;
        Ok(response)
    }

    /// Ne garde que ce qui concerne les clips retenus ; renvoie les champs entièrement écartés.
    fn trim_to_clips(&self, full: &mut Value) -> Vec<&'static str> {
        let mut clip_ids = BTreeSet::new();
        let mut mentioned = BTreeSet::new();
        for (field, _) in CLIP_LISTS {
            for clip in full[field].as_array().into_iter().flatten() {
                clip_ids.extend(clip["clip_id"].as_str().map(str::to_owned));
                collect_strings(clip, &mut mentioned);
            }
        }
        let is_kept = |id: &Value| id.as_str().is_some_and(|id| clip_ids.contains(id));
        if let Some(assets) = full["assets"].as_array_mut() {
            assets.retain(|asset| {
                asset["asset_id"]
                    .as_str()
                    .is_some_and(|id| mentioned.contains(id))
            });
        }
        if let Some(keyframes) = full["keyframes"].as_array_mut() {
            keyframes.retain(|keyframe| is_kept(&keyframe["clip_id"]));
        }
        for field in ["disabled_clip_ids", "source_audio_muted_clip_ids"] {
            if let Some(ids) = full[field].as_array_mut() {
                ids.retain(&is_kept);
            }
        }
        for field in CLIP_MAPS {
            if let Some(map) = full[field].as_object_mut() {
                map.retain(|id, _| clip_ids.contains(id));
            }
        }
        let mut omitted = vec!["text_audio"];
        if !self.include_recipes {
            omitted.push("motion_craft_recipes");
        }
        if let Some(fields) = full.as_object_mut() {
            fields.retain(|field, _| !omitted.contains(&field.as_str()));
        }
        omitted
    }
}

fn collect_strings(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            out.insert(text.clone());
        }
        Value::Array(items) => items.iter().for_each(|item| collect_strings(item, out)),
        Value::Object(fields) => fields.values().for_each(|item| collect_strings(item, out)),
        _ => {}
    }
}

fn short_label(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= LABEL_CHARS {
        return flat;
    }
    let cut: String = flat.chars().take(LABEL_CHARS).collect();
    format!("{}…", cut.trim_end())
}

fn clip_label(clip: &Value, composition: &Composition) -> String {
    let own = ["label", "text", "name", "title"]
        .into_iter()
        .filter_map(|field| clip[field].as_str())
        .find(|text| !text.trim().is_empty());
    let asset = || {
        let asset = composition.asset(clip["asset_id"].as_str()?)?;
        Some(asset.name.as_str())
    };
    short_label(own.or_else(asset).unwrap_or_default())
}

fn summarize(composition: &Composition, full: &Value, limit: usize) -> Value {
    let mut kinds_by_track: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut clips = Vec::new();
    for (field, kind) in CLIP_LISTS {
        for clip in full[field].as_array().into_iter().flatten() {
            let track_id = clip["track_id"].as_str().unwrap_or_default().to_owned();
            let clip_id = clip["clip_id"].as_str().unwrap_or_default();
            let start = clip["start_us"].as_i64().unwrap_or_default();
            let duration = clip["duration_us"].as_i64().unwrap_or_default();
            let mut entry = Map::from_iter([
                ("clip_id".to_owned(), json!(clip_id)),
                ("track_id".to_owned(), json!(track_id)),
                ("kind".to_owned(), json!(kind)),
                ("start_sec".to_owned(), json!(to_seconds(start))),
                (
                    "end_sec".to_owned(),
                    json!(to_seconds(start.saturating_add(duration))),
                ),
                ("label".to_owned(), json!(clip_label(clip, composition))),
            ]);
            if let Some(recipe) = composition.motion_craft_recipes.get(clip_id) {
                entry.insert("live_component".into(), json!(recipe.component.as_str()));
                entry.insert("mp4_dirty".into(), json!(recipe.mp4_dirty));
            }
            kinds_by_track
                .entry(track_id.clone())
                .or_default()
                .insert(kind);
            *counts.entry(track_id).or_default() += 1;
            clips.push((start, Value::Object(entry)));
        }
    }
    clips.sort_by_key(|(start, _)| *start);
    let listed = list_lightest_tracks_first(&mut clips, &counts, limit);
    let tracks: Vec<Value> = composition
        .tracks
        .iter()
        .map(|track| {
            let kind = match kinds_by_track.get(&track.track_id) {
                Some(kinds) if kinds.len() == 1 => kinds.first().copied().unwrap_or("empty"),
                Some(_) => "mixed",
                None => "empty",
            };
            json!({
                "track_id": track.track_id,
                "name": track.name,
                "kind": kind,
                "visible": track.visible,
                "locked": track.locked,
                "clip_count": counts.get(&track.track_id).copied().unwrap_or_default(),
                "clips_listed": listed.get(&track.track_id).copied().unwrap_or_default(),
            })
        })
        .collect();
    json!({
        "composition_id": composition.composition_id,
        "name": composition.name,
        "revision": composition.revision,
        "width": composition.width,
        "height": composition.height,
        "fps_num": composition.fps_num,
        "fps_den": composition.fps_den,
        "duration_sec": to_seconds(composition.duration_us()),
        "tracks": tracks,
        "clips": clips.into_iter().map(|(_, clip)| clip).collect::<Vec<_>>(),
    })
}

/// Garde les pistes les moins chargées en entier, puis les premiers clips des autres.
fn list_lightest_tracks_first(
    clips: &mut Vec<(i64, Value)>,
    counts: &BTreeMap<String, usize>,
    limit: usize,
) -> BTreeMap<String, usize> {
    let mut order: Vec<(&String, usize)> = counts.iter().map(|(id, count)| (id, *count)).collect();
    order.sort_by_key(|(_, count)| *count);
    let mut room = limit;
    let quotas: BTreeMap<String, usize> = order
        .into_iter()
        .map(|(id, count)| {
            let quota = count.min(room);
            room -= quota;
            (id.clone(), quota)
        })
        .collect();
    let mut left = quotas.clone();
    clips.retain(|(_, clip)| {
        let Some(quota) = clip["track_id"].as_str().and_then(|id| left.get_mut(id)) else {
            return false;
        };
        let keep = *quota > 0;
        *quota = quota.saturating_sub(1);
        keep
    });
    quotas
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<TimelineViewOptions, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        TimelineViewOptions::parse(&args)
    }

    fn composition() -> Composition {
        let mut composition = Composition::blank("p", "Main");
        let track_id = composition.tracks[0].track_id.clone();
        for (clip_id, start_us) in [("a", 0), ("b", 4_000_000), ("c", 9_000_000)] {
            composition.text_clips.push(
                serde_json::from_value(json!({
                    "clip_id": clip_id, "track_id": track_id, "start_us": start_us,
                    "duration_us": 2_000_000, "text": format!("Titre {clip_id}"),
                    "font_size_px": 48.0, "color_hex": "#ffffff", "x_percent": 50.0,
                    "y_percent": 50.0, "alignment": "center", "bold": false
                }))
                .expect("clip texte"),
            );
        }
        composition
    }

    #[test]
    fn no_flag_keeps_the_original_full_answer() {
        assert!(options(&[]).unwrap().is_full());
        assert!(!options(&["--summary"]).unwrap().is_full());
        assert!(options(&["--window-sec", "8:3"]).is_err());
        assert!(options(&["--clip"]).is_err());
        assert!(options(&["--inconnu"]).unwrap_err().contains("--summary"));
    }

    #[test]
    fn summary_lists_tracks_and_clips_without_the_heavy_fields() {
        let view = options(&["--summary"]).unwrap().render(&composition()).unwrap();
        let summary = &view["summary"];
        assert_eq!(view["filtered"], false);
        assert_eq!(summary["clips"].as_array().unwrap().len(), 3);
        assert_eq!(summary["clips"][1]["start_sec"], 4.0);
        assert_eq!(summary["clips"][1]["label"], "Titre b");
        assert_eq!(summary["tracks"][0]["clip_count"], 3);
        assert_eq!(summary["tracks"][0]["kind"], "text");
        assert!(view.get("composition").is_none());
    }

    #[test]
    fn a_dense_caption_track_does_not_flood_the_summary() {
        let mut composition = composition();
        let sparse = composition.tracks[0].track_id.clone();
        let mut dense = composition.tracks[0].clone();
        dense.track_id = "captions".into();
        composition.tracks.push(dense);
        let template = composition.text_clips[0].clone();
        for index in 0..200 {
            let mut clip = template.clone();
            clip.clip_id = format!("caption-{index}");
            clip.track_id = "captions".into();
            clip.start_us = index * 2_000_000;
            composition.text_clips.push(clip);
        }
        let view = options(&["--summary"]).unwrap().render(&composition).unwrap();
        let clips = view["summary"]["clips"].as_array().unwrap();
        assert_eq!(clips.len(), SUMMARY_CLIPS);
        assert_eq!(clips.iter().filter(|clip| clip["track_id"] == sparse.as_str()).count(), 3);
        let track = view["summary"]["tracks"].as_array().unwrap().last().unwrap();
        assert_eq!((&track["clip_count"], &track["clips_listed"]), (&json!(200), &json!(13)));
        assert!(view["hint"].as_str().unwrap().contains("--track"));
        assert!(view.to_string().len() < 5 * 1024, "{} o", view.to_string().len());

        let track_only = options(&["--summary", "--track", "captions"]).unwrap().render(&composition).unwrap();
        assert_eq!(track_only["summary"]["clips"].as_array().unwrap().len(), 200);
    }

    #[test]
    fn window_keeps_only_intersecting_clips() {
        let view = options(&["--window-sec", "2:5"]).unwrap().render(&composition()).unwrap();
        assert_eq!(view["filtered"], true);
        assert_eq!(view["total_clips_in_composition"], 3);
        let clips = view["composition"]["text_clips"].as_array().unwrap();
        assert_eq!(clips.len(), 1, "la borne de fin d'un clip est exclue");
        assert_eq!(clips[0]["clip_id"], "b");
        assert!(view["composition"].get("text_audio").is_none());
        assert!(view["composition"].get("motion_craft_recipes").is_none());
    }

    #[test]
    fn filters_combine_and_unknown_targets_are_explained() {
        let composition = composition();
        let view = options(&["--window-sec", "0:20", "--clip", "c", "--include-recipes"])
            .unwrap()
            .render(&composition)
            .unwrap();
        assert_eq!(view["composition"]["text_clips"][0]["clip_id"], "c");
        assert!(view["composition"]["motion_craft_recipes"].is_object());
        let error = options(&["--track", "absente"])
            .unwrap()
            .render(&composition)
            .unwrap_err();
        assert!(error.contains(&composition.tracks[0].track_id));
    }
}
