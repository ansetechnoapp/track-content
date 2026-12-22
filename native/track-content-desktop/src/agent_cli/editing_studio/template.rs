use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::template_catalog_db::{
    TemplateLinkedSkill, load_linked_skill, local_board_path_for_sha256, search_catalog,
    sync_catalog_index,
};
use crate::editing_studio::{
    Composition, StudioStore, TemplateInstanceMetadata, TemplateManifest, apply_template_component,
    apply_template_with_options, build_motion_template_manifest, find_any_manifest,
    find_backdrop_track_entry, is_backdrop_track_name, load_template_catalog, save_custom_manifest,
    template_instance_summary,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    template_id: String,
    start_us: i64,
    #[serde(default)]
    instance_id: Option<String>,
    #[serde(default)]
    allow_version_upgrade: Option<bool>,
    #[serde(default)]
    expected_skill_sha256: Option<String>,
    #[serde(default)]
    component_track: Option<String>,
    #[serde(default)]
    target_track_id: Option<String>,
    #[serde(default)]
    transparent_background: Option<bool>,
    #[serde(default)]
    parameters: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveCustomRequest {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    clip_ids: Vec<String>,
    template_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    overwrite: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchRequest {
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    ratio: Option<String>,
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_search_limit")]
    limit: usize,
}

fn default_search_limit() -> usize {
    12
}

pub fn search(query_or_request: Option<&str>) -> Result<(), String> {
    let request = match query_or_request {
        None => SearchRequest {
            query: None,
            kind: None,
            ratio: None,
            offset: 0,
            limit: 12,
        },
        Some(arg) if arg.ends_with(".json") && std::path::Path::new(arg).is_file() => {
            read_json(arg, MAX_REQUEST_BYTES)?
        }
        Some(text) => SearchRequest {
            query: Some(text.to_owned()),
            kind: None,
            ratio: None,
            offset: 0,
            limit: 12,
        },
    };
    let result = search_catalog(
        request.query.as_deref(),
        request.kind.as_deref(),
        request.ratio.as_deref(),
        request.offset,
        request.limit,
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "search": result,
    }))
}

pub fn index() -> Result<(), String> {
    let count = sync_catalog_index()?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "indexed": true,
        "count": count,
    }))
}

pub fn list() -> Result<(), String> {
    let manifests = load_template_catalog()?.visible_manifests();
    let templates = manifests
        .iter()
        .map(template_catalog_entry)
        .collect::<Vec<_>>();
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "templates": templates,
    }))
}

pub fn show(template_id: &str) -> Result<(), String> {
    let manifest = find_any_manifest(template_id)?;
    print_json(&template_show_payload(&manifest))
}

fn linked_skill_state(manifest: &TemplateManifest) -> (Option<TemplateLinkedSkill>, Value) {
    let Some(skill_id) = manifest.skill_id.as_deref() else {
        return (None, json!({ "status": "not_linked" }));
    };
    let (skill, load_error) = match load_linked_skill(skill_id) {
        Ok(Some(skill)) => (Some(skill), None),
        Ok(None) => (None, None),
        Err(error) => (None, Some(error)),
    };
    linked_skill_state_from_load(manifest, skill, load_error.as_deref())
}

fn linked_skill_state_from_load(
    manifest: &TemplateManifest,
    skill: Option<TemplateLinkedSkill>,
    load_error: Option<&str>,
) -> (Option<TemplateLinkedSkill>, Value) {
    let details = linked_skill_verification(manifest, skill.as_ref(), load_error);
    (skill, details)
}

fn linked_skill_verification(
    manifest: &TemplateManifest,
    skill: Option<&TemplateLinkedSkill>,
    load_error: Option<&str>,
) -> Value {
    let Some(skill_id) = manifest.skill_id.as_deref() else {
        return json!({ "status": "not_linked" });
    };
    let expected_version = manifest.skill_version.as_deref();
    let expected_sha256 = manifest.skill_sha256.as_deref();
    let status = match skill {
        None if load_error.is_some() => "unavailable",
        None => "missing",
        Some(_) if expected_version.is_none() && expected_sha256.is_none() => "unpinned",
        Some(skill)
            if skill.version.as_deref() == expected_version
                && expected_sha256
                    .is_some_and(|expected| skill.sha256.eq_ignore_ascii_case(expected)) =>
        {
            "verified"
        }
        Some(_) => "mismatch",
    };
    json!({
        "status": status,
        "skill_id": skill_id,
        "expected": {
            "version": expected_version,
            "sha256": expected_sha256,
        },
        "actual": skill.map(|skill| json!({
            "version": skill.version,
            "sha256": skill.sha256,
            "source": skill.source,
        })),
        "error": load_error,
    })
}

/// Refuse une application quand l'agent n'a pas lu le skill lié attendu.
fn validate_expected_skill_sha256(verification: &Value, expected: Option<&str>) -> Result<(), String> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let status = verification
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("missing");
    let actual = verification
        .get("actual")
        .and_then(|actual| actual.get("sha256"))
        .and_then(Value::as_str);
    if status == "verified" && actual.is_some_and(|digest| digest.eq_ignore_ascii_case(expected))
    {
        return Ok(());
    }
    Err(format!(
        "Le skill lié ne correspond pas à expected_skill_sha256 (statut « {status} »). Relis `editing-studio template show` avant de relancer l’application."
    ))
}

/// Avertissements non bloquants exposés par les commandes `show` et `apply`.
fn template_warnings(
    manifest: &TemplateManifest,
    verification: &Value,
    expected_skill_sha256: Option<&str>,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let status = verification
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("missing");
    if !matches!(status, "verified" | "not_linked") {
        warnings.push(format!(
            "Skill lié non vérifié (statut « {status} ») : relis le skill avant de valider le rendu."
        ));
    }
    if expected_skill_sha256.is_none() && status != "not_linked" {
        warnings.push(
            "expected_skill_sha256 absent : l’agent n’a pas confirmé avoir lu le skill lié."
                .to_owned(),
        );
    }
    if let Some(warning) =
        crate::editing_studio::template_reference::reference_rights_warning(manifest)
    {
        warnings.push(warning.to_owned());
    }
    let fonts = manifest.declared_fonts();
    if !fonts.is_empty() {
        warnings.push(format!(
            "Polices déclarées à vérifier dans le renderer : {}.",
            fonts.join(", ")
        ));
    }
    warnings
}

fn template_show_payload(manifest: &TemplateManifest) -> Value {
    let components = manifest
        .timeline_recipe
        .clips
        .iter()
        .map(|clip| {
            json!({
                "name": clip.label.as_deref().unwrap_or(&clip.role),
                "kind": clip.kind,
                "role": clip.role,
                "track": clip.track,
                "offset_us": clip.offset_us,
                "duration_us": clip.duration_us,
                "end_us": clip.offset_us.saturating_add(clip.duration_us),
                "parameter_key": clip.parameter_key,
                "list_index": clip.list_index,
                "text_template": clip.text_template,
            })
        })
        .collect::<Vec<_>>();
    let clips = manifest
        .timeline_recipe
        .clips
        .iter()
        .map(|clip| {
            json!({
                "role":clip.role,
                "kind":clip.kind,
                "track":clip.track,
                "offset_us":clip.offset_us,
                "end_us":clip.offset_us.saturating_add(clip.duration_us),
                "duration_us":clip.duration_us,
                "parameter_key":clip.parameter_key,
                "list_index":clip.list_index,
                "text_template":clip.text_template,
                "style":clip.style,
                "keyframes":clip.keyframes,
            })
        })
        .collect::<Vec<_>>();
    let (linked_skill, linked_skill_verification) = linked_skill_state(manifest);
    let warnings = template_warnings(manifest, &linked_skill_verification, None);
    let fonts = manifest.declared_fonts();
    let reference_source = manifest.reference.as_ref().map(|link| {
        match crate::editing_studio::template_reference::load_reference(link) {
            Ok(Some(reference)) => json!({ "status": "loaded", "record": reference }),
            Ok(None) => json!({
                "status": "missing",
                "id": link.id,
                "version": link.version,
            }),
            Err(error) => json!({
                "status": "invalid",
                "id": link.id,
                "version": link.version,
                "error": error,
            }),
        }
    });
    let board_local_path = manifest
        .board_sha256
        .as_deref()
        .and_then(local_board_path_for_sha256)
        .map(|path| path.to_string_lossy().into_owned());
    json!({
        "schema_version": SCHEMA_VERSION,
        "template": manifest,
        "components": components,
        "linked_skill": linked_skill,
        "linked_skill_verification": linked_skill_verification,
        "declared_fonts": fonts,
        "warnings": warnings,
        "reference_source": reference_source,
        "board": {
            "sha256": manifest.board_sha256,
            "local_path": board_local_path,
            "urls": manifest.board_urls,
        },
        "timeline_preview": {
            "duration_seconds_default": manifest.duration_seconds_default,
            "duration_seconds_range": manifest.duration_seconds_range,
            "duration_us_default": manifest.default_duration_us(),
            "duration_us_range": manifest.duration_range_us(),
            "supported_aspect_ratios": manifest.supported_aspect_ratios,
            "beat_markers": manifest.beat_markers.iter().map(|marker| json!({
                "id": marker.id,
                "label": marker.label,
                "offset_us": marker.offset_us,
            })).collect::<Vec<_>>(),
            "tracks": manifest.timeline_recipe.tracks,
            "clips": clips,
        }
    })
}

pub fn apply(request_path: &str) -> Result<(), String> {
    let request: ApplyRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let manifest = find_any_manifest(&request.template_id)?;
    let (_, linked_skill_verification) = linked_skill_state(&manifest);
    validate_expected_skill_sha256(
        &linked_skill_verification,
        request.expected_skill_sha256.as_deref(),
    )?;
    let warnings = template_warnings(
        &manifest,
        &linked_skill_verification,
        request.expected_skill_sha256.as_deref(),
    );
    let mut store = StudioStore::open()?;
    let mut composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or("La composition demandée n’existe pas dans ce projet.")?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }

    if let Some(component_track) = request.component_track.as_deref() {
        let created_clip_ids = apply_template_component(
            &mut composition,
            &request.template_id,
            component_track,
            request.target_track_id.as_deref(),
            request.start_us,
            &request.parameters,
        )?;
        let saved = store.save_composition(&composition)?;
        crate::events::cli_notify::notify_composition_changed(
            &request.project_id,
            &request.composition_id,
            saved.revision,
            false,
        );
        print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "project_id": request.project_id,
            "composition_id": request.composition_id,
            "previous_revision": request.expected_revision,
            "saved_revision": saved.revision,
            "component_track": component_track,
            "created_clip_ids": created_clip_ids,
            "linked_skill_verification": linked_skill_verification,
            "declared_fonts": manifest.declared_fonts(),
            "warnings": warnings,
            "composition": saved,
        }))?;
        return Ok(());
    }

    let instance = apply_template_with_options(
        &mut composition,
        &request.template_id,
        request.start_us,
        &request.parameters,
        request.instance_id.as_deref(),
        request.allow_version_upgrade.unwrap_or(false),
    )?;
    if request.transparent_background == Some(true) {
        hide_backdrop_track(&mut composition, &instance)?;
    }
    let saved = store.save_composition(&composition)?;
    crate::events::cli_notify::notify_composition_changed(
        &request.project_id,
        &request.composition_id,
        saved.revision,
        false,
    );
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "template_instance": template_instance_summary(&instance),
        "linked_skill_verification": linked_skill_verification,
        "declared_fonts": manifest.declared_fonts(),
        "warnings": warnings,
        "composition": saved,
    }))
}

/// Enregistre une sélection de calques texte comme gabarit motion personnel.
///
/// Le constructeur de manifeste est partagé avec le Studio
/// (`build_motion_template_manifest`) : seules la persistance et la
/// synchronisation du catalogue d'index vivent ici.
pub fn save_custom(request_path: &str) -> Result<(), String> {
    let request: SaveCustomRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let _ = validate_save_custom_request(&request)?;
    let store = StudioStore::open()?;
    let composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or("La composition demandée n’existe pas dans ce projet.")?;
    let payload = execute_save_custom(
        &composition,
        &request,
        |id| find_any_manifest(id).is_ok(),
        save_custom_manifest,
        sync_catalog_index,
    )?;
    print_json(&payload)
}

fn execute_save_custom(
    composition: &Composition,
    request: &SaveCustomRequest,
    manifest_exists: impl FnOnce(&str) -> bool,
    write_manifest: impl FnOnce(&TemplateManifest) -> Result<std::path::PathBuf, String>,
    sync_index: impl FnOnce() -> Result<usize, String>,
) -> Result<Value, String> {
    let unique = validate_save_custom_request(request)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de réessayer.",
            request.expected_revision, composition.revision
        ));
    }
    let selected = unique.iter().map(|clip_id| (*clip_id).to_owned()).collect();
    let manifest = build_motion_template_manifest(
        composition,
        &selected,
        &request.template_id,
        &request.name,
    )?;
    if !request.overwrite && manifest_exists(&manifest.id) {
        return Err(format!(
            "Un gabarit nommé « {} » existe déjà dans le catalogue ; passe overwrite=true pour le remplacer.",
            manifest.id
        ));
    }
    let path = write_manifest(&manifest)?;
    let indexed = sync_index()?;
    Ok(json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "template_id": manifest.id,
        "path": path.to_string_lossy(),
        "manifest": manifest,
        "indexed_templates": indexed,
    }))
}

/// Refuse une sélection vide, répétée ou un identifiant de gabarit invalide avant
/// tout accès à la base Desktop.
fn validate_save_custom_request(
    request: &SaveCustomRequest,
) -> Result<std::collections::HashSet<&str>, String> {
    if request.clip_ids.is_empty() {
        return Err("clip_ids doit sélectionner au moins un calque texte.".into());
    }
    if request.template_id.trim().is_empty()
        || crate::editing_studio::motion_slug(&request.template_id).len() < 3
    {
        return Err(
            "template_id doit contenir au moins trois lettres ou chiffres non accentués.".into(),
        );
    }
    let mut unique = std::collections::HashSet::with_capacity(request.clip_ids.len());
    for clip_id in &request.clip_ids {
        if !unique.insert(clip_id.as_str()) {
            return Err(format!("clip_ids contient deux fois « {clip_id} »."));
        }
    }
    Ok(unique)
}

/// Pose une scène par-dessus un rush existant en retirant son fond opaque.
fn hide_backdrop_track(
    composition: &mut Composition,
    instance: &TemplateInstanceMetadata,
) -> Result<(), String> {
    let track_id = find_backdrop_track_entry(instance)
        .map(|(_, id)| id)
        .ok_or("Le gabarit ne déclare pas de piste de fond à masquer.")?;
    composition
        .tracks
        .iter_mut()
        .find(|track| track.track_id == track_id)
        .ok_or("La piste de fond du gabarit n’existe plus dans la composition.")?
        .visible = false;
    Ok(())
}

fn template_catalog_entry(manifest: &TemplateManifest) -> Value {
    json!({
        "id": manifest.id,
        "version": manifest.version,
        "kind": manifest.kind.as_deref().unwrap_or("scene"),
        "category": manifest.category,
        "name": manifest.name,
        "description": manifest.description,
        "duration_seconds_default": manifest.duration_seconds_default,
        "duration_seconds_range": manifest.duration_seconds_range,
        "duration_us_default": manifest.default_duration_us(),
        "duration_us_range": manifest.duration_range_us(),
        "supported_aspect_ratios": manifest.supported_aspect_ratios,
        "beat_markers": manifest.beat_markers,
        "parameters": manifest.parameters,
        "native_clip_count": manifest.timeline_recipe.clips.len(),
        "tracks": manifest.timeline_recipe.tracks.iter().map(|track| &track.name).collect::<Vec<_>>(),
        "decomposable_components": manifest
            .timeline_recipe
            .tracks
            .iter()
            .map(|track| &track.name)
            .filter(|name| !is_backdrop_track_name(name))
            .collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod show_tests {
    use super::*;

    #[test]
    fn show_payload_exposes_parameters_components_bounds_and_preview_recipe() {
        let manifest = crate::editing_studio::bundled_manifests()
            .expect("bundled templates load")
            .into_iter()
            .next()
            .expect("at least one bundled template");
        let payload = template_show_payload(&manifest);
        assert_eq!(payload["template"]["id"], manifest.id);
        assert!(payload["template"]["parameters"].is_array());
        assert!(payload["template"]["durationSecondsRange"].is_array());
        assert!(payload["components"].is_array());
        assert!(payload["timeline_preview"]["clips"].is_array());
        assert!(payload["timeline_preview"]["tracks"].is_array());
    }

    #[test]
    fn apply_rejects_mismatched_expected_skill_sha256_and_passes_when_exact() {
        let expected = "A".repeat(64);
        let verified = json!({
            "status": "verified",
            "actual": { "sha256": expected.to_ascii_lowercase() },
        });
        validate_expected_skill_sha256(&verified, Some(&expected)).unwrap();

        let mismatch = json!({
            "status": "verified",
            "actual": { "sha256": "b".repeat(64) },
        });
        assert!(validate_expected_skill_sha256(&mismatch, Some(&expected)).is_err());

        let unverified = json!({
            "status": "mismatch",
            "actual": { "sha256": expected.to_ascii_lowercase() },
        });
        assert!(validate_expected_skill_sha256(&unverified, Some(&expected)).is_err());
    }

    #[test]
    fn show_skill_verification_reports_mismatch_and_keeps_actual_digest() {
        let mut manifest = crate::editing_studio::bundled_manifests()
            .expect("bundled templates load")
            .into_iter()
            .next()
            .expect("at least one bundled template");
        manifest.skill_id = Some("synthetic-skill".into());
        manifest.skill_version = Some("1.2.0".into());
        manifest.skill_sha256 = Some("a".repeat(64));
        let loaded = TemplateLinkedSkill {
            skill_id: "synthetic-skill".into(),
            title: "Synthetic".into(),
            summary: "Synthetic fixture".into(),
            markdown: "# Synthetic".into(),
            rules: serde_json::json!({ "version": "1.2.0" }),
            version: Some("1.2.0".into()),
            sha256: "b".repeat(64),
            source: "hub_files".into(),
        };

        let (retained, verification) = linked_skill_state_from_load(&manifest, Some(loaded), None);
        assert_eq!(verification["status"], "mismatch");
        assert_eq!(verification["actual"]["sha256"], "b".repeat(64));
        assert_eq!(retained.as_ref().unwrap().markdown, "# Synthetic");

        manifest.skill_sha256 = Some("b".repeat(64));
        let verification = linked_skill_verification(&manifest, retained.as_ref(), None);
        assert_eq!(verification["status"], "verified");
    }

    #[test]
    fn hide_backdrop_track_supports_playbook_t_fond() {
        use crate::editing_studio::{CompositionAspectRatio, apply_template, find_any_manifest};

        let manifest = find_any_manifest("motion-scenes-collection").unwrap();
        let mut composition = Composition::blank_with_aspect_ratio(
            "playbook-t-fond-test",
            "Collection",
            CompositionAspectRatio::Landscape16x9,
        );
        let instance = apply_template(
            &mut composition,
            "motion-scenes-collection",
            0,
            &Map::new(),
            None,
        )
        .unwrap();
        assert!(instance.track_ids.contains_key("T_Fond"));
        hide_backdrop_track(&mut composition, &instance).unwrap();
        let backdrop_track_id = instance.track_ids["T_Fond"].clone();
        assert!(
            !composition
                .tracks
                .iter()
                .find(|track| track.track_id == backdrop_track_id)
                .unwrap()
                .visible
        );
        let entry = template_catalog_entry(&manifest);
        let components = entry["decomposable_components"].as_array().unwrap();
        assert!(!components.iter().any(|name| name == "T_Fond"));
        assert!(components.iter().any(|name| name == "T_Chapitre"));
    }

    #[test]
    fn show_rejects_unknown_template_ids() {
        assert!(find_any_manifest("no-such-template-id").is_err());
    }
}

#[cfg(test)]
mod save_custom_tests {
    use super::*;

    fn request(clip_ids: &[&str], template_id: &str) -> SaveCustomRequest {
        SaveCustomRequest {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            expected_revision: 4,
            clip_ids: clip_ids.iter().map(|id| (*id).to_owned()).collect(),
            template_id: template_id.into(),
            name: "Mon gabarit".into(),
            overwrite: false,
        }
    }

    #[test]
    fn the_request_rejects_empty_duplicate_and_invalid_selections() {
        let error = validate_save_custom_request(&request(&[], "mon-gabarit")).unwrap_err();
        assert!(error.contains("au moins un calque texte"));
        let error = validate_save_custom_request(&request(&["clip-a", "clip-a"], "mon-gabarit"))
            .unwrap_err();
        assert!(error.contains("deux fois"));
        let error = validate_save_custom_request(&request(&["clip-a"], "   ")).unwrap_err();
        assert!(error.contains("template_id"));
        let error = validate_save_custom_request(&request(&["clip-a"], "ab")).unwrap_err();
        assert!(error.contains("trois lettres"));
        assert_eq!(
            validate_save_custom_request(&request(&["clip-a", "clip-b"], "mon-gabarit"))
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn save_custom_enforces_revision_guards_collisions_and_builds_manifest() {
        use crate::editing_studio::{TextAlignment, TextClip};

        let mut composition = Composition::blank("project-a", "Montage");
        composition.revision = 4;
        let track_id = composition.tracks[0].track_id.clone();
        composition.text_clips.push(TextClip {
            clip_id: "clip-a".into(),
            track_id,
            start_us: 1_000_000,
            duration_us: 2_500_000,
            text: "Titre clé".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 45.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });

        let mut stale = request(&["clip-a"], "Mon Gabarit!");
        stale.expected_revision = 3;
        let error = execute_save_custom(
            &composition,
            &stale,
            |_| false,
            |_| unreachable!(),
            || unreachable!(),
        )
        .unwrap_err();
        assert!(error.contains("Révision périmée"));

        let colliding = request(&["clip-a"], "Mon Gabarit!");
        let error = execute_save_custom(
            &composition,
            &colliding,
            |id| id == "mon-gabarit",
            |_| unreachable!(),
            || unreachable!(),
        )
        .unwrap_err();
        assert!(error.contains("existe déjà"));

        let mut overwrite = request(&["clip-a"], "Mon Gabarit!");
        overwrite.overwrite = true;
        let result = execute_save_custom(
            &composition,
            &overwrite,
            |_| true,
            |manifest| {
                Ok(std::path::PathBuf::from(format!(
                    "/tmp/{}.v1.json",
                    manifest.id
                )))
            },
            || Ok(12),
        )
        .unwrap();
        assert_eq!(result["template_id"], "mon-gabarit");
        assert_eq!(result["indexed_templates"], 12);
        assert_eq!(result["manifest"]["id"], "mon-gabarit");
        assert_eq!(result["manifest"]["name"], "Mon gabarit");
    }

    #[test]
    fn the_request_is_strict_about_unknown_fields_and_required_bounds() {
        let missing_revision: serde_json::Value = serde_json::from_str(
            r#"{"project_id":"project-a","composition_id":"composition-a","clip_ids":["clip-a"],"template_id":"mon-gabarit"}"#,
        )
        .unwrap();
        assert!(serde_json::from_value::<SaveCustomRequest>(missing_revision).is_err());

        let unknown: serde_json::Value = serde_json::from_str(
            r#"{"project_id":"project-a","composition_id":"composition-a","expected_revision":4,"clip_ids":["clip-a"],"template_id":"mon-gabarit","name":"X","start_us":0}"#,
        )
        .unwrap();
        assert!(serde_json::from_value::<SaveCustomRequest>(unknown).is_err());
    }
}
