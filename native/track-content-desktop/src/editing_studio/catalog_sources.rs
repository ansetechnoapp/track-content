//! Collecteurs de sources pour StudioCatalog (Lot X3 — T09).

use std::collections::HashSet;

use serde_json::{Value, json};

use super::asset_vault::{CATALOG_PREFIX, VaultPaths, cache, manifest};
use super::catalog::{CatalogDomain, StudioCatalogItem};
use super::composition::CompositionClipEffectKind;
use super::stage_worlds::stage_world_catalog;
use super::subprojects::list_subprojects;
use super::template_catalog_db::search_catalog_at;
use super::text_motion_templates::text_motion_template_catalog_json;

pub(super) fn collect_text_styles(favorites: &HashSet<String>) -> Vec<StudioCatalogItem> {
    let presets = [
        ("text:default", "Classique", "Texte standard", "Police neutre lisible", "#FFFFFF", "#181B22", "#3B4252", "Aa"),
        ("text:main_title", "Titres", "Titre Principal", "Accroche large et contrastée", "#F8FAFC", "#0F172A", "#38BDF8", "TITRE"),
        ("text:subtitle", "Sous-titres", "Sous-titre Cinéma", "Bas d'écran lisible", "#F1F5F9", "#111827", "#475569", "Sous-titre"),
        ("text:accent_badge", "Badges", "Badge Accent", "Pastille mot-clé dynamique", "#0F172A", "#38BDF8", "#0284C7", "BADGE"),
        ("text:framed_callout", "Cartels", "Cartel Encadré", "Encadré éditorial structuré", "#F8FAFC", "#1E293B", "#94A3B8", "CARTEL"),
        ("text:highlight_yellow", "Surlignage", "Surligné Jaune", "Mise en avant documentaire", "#111827", "#FACC15", "#CA8A04", "FOCUS"),
    ];

    let mut out: Vec<StudioCatalogItem> = presets
        .into_iter()
        .map(|(id, cat, title, sub, fg, bg, border, pill)| StudioCatalogItem {
            id: id.to_string(),
            domain: CatalogDomain::TextStyles.as_str().to_string(),
            category: cat.to_string(),
            title: title.to_string(),
            subtitle: sub.to_string(),
            tags: vec!["texte".into(), cat.to_lowercase(), title.to_lowercase()],
            aspect_ratio: None,
            slot_count: Some(1),
            duration_sec: Some(3.0),
            license: "local_builtin".to_string(),
            favorite: favorites.contains(id),
            niche_score: 0,
            niche_matched: false,
            preview_style: json!({ "colorHex": fg, "bgHex": bg, "borderHex": border, "pill": pill }),
        })
        .collect();

    if let Ok(Value::Object(map)) = text_motion_template_catalog_json()
        && let Some(Value::Array(items)) = map.get("templates")
    {
        for entry in items.iter().take(12) {
            let Some(raw_id) = entry.get("id").and_then(Value::as_str) else { continue; };
            let title = entry.get("label").or_else(|| entry.get("name")).and_then(Value::as_str).unwrap_or(raw_id);
            let cat = entry.get("category").and_then(Value::as_str).unwrap_or("Motion Texte");
            let full_id = format!("webstyle:{raw_id}");
            out.push(StudioCatalogItem {
                id: full_id.clone(),
                domain: CatalogDomain::TextStyles.as_str().to_string(),
                category: cat.to_string(),
                title: title.to_string(),
                subtitle: "Style texte animé".to_string(),
                tags: vec!["texte".into(), "motion".into(), cat.to_lowercase()],
                aspect_ratio: None,
                slot_count: Some(1),
                duration_sec: Some(3.0),
                license: "local_builtin".to_string(),
                favorite: favorites.contains(&full_id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#1E293B", "borderHex": "#64748B", "pill": "MOTION" }),
            });
        }
    }

    for preset in super::text_art_presets::text_art_catalog() {
        let id = format!("text_art:{}", preset.slug);
        out.push(StudioCatalogItem {
            id: id.clone(),
            domain: CatalogDomain::TextStyles.as_str().to_string(),
            category: "Effets ART".to_string(),
            title: preset.label.to_string(),
            subtitle: preset.description.to_string(),
            tags: vec!["texte".into(), "art".into(), preset.slug.to_string()],
            aspect_ratio: None,
            slot_count: Some(1),
            duration_sec: Some(3.0),
            license: "local_builtin".to_string(),
            favorite: favorites.contains(&id),
            niche_score: 0,
            niche_matched: false,
            preview_style: json!({
                "colorHex": preset.color_hex,
                "bgHex": preset.bg_hex.unwrap_or("#111827"),
                "borderHex": preset.frame_hex.unwrap_or("#475569"),
                "pill": "ART"
            }),
        });
    }

    for tpl in super::text_art_presets::text_editorial_templates() {
        let id = format!("text_tpl:{}", tpl.slug);
        out.push(StudioCatalogItem {
            id: id.clone(),
            domain: CatalogDomain::TextStyles.as_str().to_string(),
            category: "Modèles éditoriaux".to_string(),
            title: tpl.label.to_string(),
            subtitle: tpl.description.to_string(),
            tags: vec!["texte".into(), "modele".into(), "editorial".into(), tpl.slug.to_string()],
            aspect_ratio: None,
            slot_count: Some(2),
            duration_sec: Some(4.0),
            license: "local_builtin".to_string(),
            favorite: favorites.contains(&id),
            niche_score: 0,
            niche_matched: false,
            preview_style: json!({
                "colorHex": tpl.primary_color,
                "bgHex": tpl.bg_hex,
                "borderHex": tpl.accent_hex,
                "pill": "MODÈLE"
            }),
        });
    }

    out
}

pub(super) fn collect_transitions(favorites: &HashSet<String>) -> Vec<StudioCatalogItem> {
    super::visual_fx_ir::TransitionKind::all()
        .iter()
        .map(|kind| {
            let id = format!("transition:{}", kind.slug());
            StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::Transitions.as_str().to_string(),
                category: kind.category().to_string(),
                title: kind.label_fr().to_string(),
                subtitle: format!("Transition {} ({:.2} s)", kind.category(), kind.default_duration_us() as f64 / 1_000_000.0),
                tags: vec!["transition".into(), "cut".into(), kind.slug().to_string(), kind.category().to_lowercase()],
                aspect_ratio: None,
                slot_count: Some(2),
                duration_sec: Some(kind.default_duration_us() as f64 / 1_000_000.0),
                license: "local_builtin".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({
                    "colorHex": "#F8FAFC",
                    "bgHex": "#1E293B",
                    "borderHex": "#38BDF8",
                    "pill": kind.category().to_uppercase()
                }),
            }
        })
        .collect()
}

pub(super) fn collect_effects(favorites: &HashSet<String>) -> Vec<StudioCatalogItem> {
    let mut out: Vec<StudioCatalogItem> = CompositionClipEffectKind::ALL
        .iter()
        .map(|kind| {
            let (slug, cat, title, sub, bg, border, pill) = match kind {
                CompositionClipEffectKind::Grayscale => ("grayscale", "Couleur", "Noir & Blanc", "Désaturation documentaire", "#27272A", "#71717A", "N&B"),
                CompositionClipEffectKind::Sepia => ("sepia", "Couleur", "Sépia Archive", "Teinte chaude rétro", "#451A03", "#D97706", "SÉPIA"),
                CompositionClipEffectKind::GaussianBlur => ("gaussian_blur", "Flou", "Flou Gaussien", "Adoucissement arrière-plan", "#1E293B", "#38BDF8", "FLOU"),
                CompositionClipEffectKind::DropShadow => ("drop_shadow", "Ombre & lueur", "Ombre Portée", "Détachement du premier plan", "#0F172A", "#64748B", "OMBRE"),
                CompositionClipEffectKind::Glow => ("glow", "Ombre & lueur", "Lueur Douce", "Halo lumineux accentué", "#1E1B4B", "#818CF8", "GLOW"),
                CompositionClipEffectKind::ColorAdjust => ("color_adjust", "Couleur", "Correction Couleur", "Contraste & saturation", "#172554", "#60A5FA", "COLOR"),
                CompositionClipEffectKind::Vignette => ("vignette", "Couleur", "Vignette Cinéma", "Assombrissement des bords", "#18181B", "#52525B", "VIGN"),
            };
            let id = format!("effect:{slug}");
            StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::Effects.as_str().to_string(),
                category: cat.to_string(),
                title: title.to_string(),
                subtitle: sub.to_string(),
                tags: vec!["effet".into(), cat.to_lowercase(), slug.to_string()],
                aspect_ratio: None,
                slot_count: None,
                duration_sec: None,
                license: "local_builtin".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": bg, "borderHex": border, "pill": pill }),
            }
        })
        .collect();
    for (slug, title, subtitle) in [
        ("hand_drawn_outline", "Dessin à la main", "Contour sujet ONNX + halo contrasté"),
        ("edge_sparkle", "Scintillement du bord", "Lueur douce calibrée sur le sujet"),
        ("polaroid_popout", "Polaroid pop-out", "Cadre arrondi sur sujet + ombre + zoom"),
        ("behind_people", "Texte derrière le sujet", "Place le titre derrière le personnage"),
    ] {
        let id = format!("subject:{slug}");
        out.push(StudioCatalogItem {
            id: id.clone(),
            domain: CatalogDomain::Effects.as_str().to_string(),
            category: "Sujet & Corps".to_string(),
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            tags: vec!["sujet".into(), "onnx".into(), "masque".into(), "detourage".into(), slug.to_string()],
            aspect_ratio: None,
            slot_count: Some(1),
            duration_sec: None,
            license: "local_builtin".to_string(),
            favorite: favorites.contains(&id),
            niche_score: 0,
            niche_matched: false,
            preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#0F172A", "borderHex": "#22D3EE", "pill": "SUJET" }),
        });
    }
    out
}

pub(super) fn collect_filters_worlds(favorites: &HashSet<String>) -> Vec<StudioCatalogItem> {
    let mut out: Vec<StudioCatalogItem> = super::visual_fx_ir::ColorLutPreset::all()
        .iter()
        .map(|preset| {
            let id = format!("lut:{}", preset.slug());
            StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::FiltersWorlds.as_str().to_string(),
                category: "Filtres & LUTs".to_string(),
                title: preset.label_fr().to_string(),
                subtitle: format!("LUT couleur · {}", preset.category()),
                tags: vec!["lut".into(), "filtre".into(), "grade".into(), preset.slug().to_string()],
                aspect_ratio: None,
                slot_count: Some(1),
                duration_sec: None,
                license: "local_builtin".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({
                    "colorHex": "#F8FAFC",
                    "bgHex": "#0F172A",
                    "borderHex": "#F59E0B",
                    "pill": "LUT"
                }),
            }
        })
        .collect();

    out.extend(stage_world_catalog()
        .into_iter()
        .map(|w| {
            let slug = w.world_id.to_lowercase();
            let id = format!("world:{}", w.world_id);
            StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::FiltersWorlds.as_str().to_string(),
                category: "Worlds 2.5D".to_string(),
                title: w.title.clone(),
                subtitle: w.summary.clone(),
                tags: vec!["world".into(), "ambiance".into(), slug],
                aspect_ratio: Some("16:9".to_string()),
                slot_count: None,
                duration_sec: None,
                license: "local_builtin".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": w.config.background_hex, "borderHex": "#38BDF8", "pill": "WORLD" }),
            }
        })
        .collect::<Vec<_>>());

    let looks = [
        ("adjust:contrast_doc", "Contraste Doc", "Contraste net pour reportage", "#18181B", "#E4E4E7"),
        ("adjust:warm_film", "Film Chaleureux", "Tons chauds cinéma", "#431407", "#FB923C"),
        ("adjust:cold_tech", "Tech Froid", "Dominante bleutée analytique", "#0C4A6E", "#38BDF8"),
        ("adjust:bw_archive", "Archive N&B", "Contraste monochrome", "#27272A", "#A1A1AA"),
    ];
    for (id, title, sub, bg, border) in looks {
        out.push(StudioCatalogItem {
            id: id.to_string(),
            domain: CatalogDomain::FiltersWorlds.as_str().to_string(),
            category: "Ajustement rapide".to_string(),
            title: title.to_string(),
            subtitle: sub.to_string(),
            tags: vec!["filtre".into(), "ajustement".into(), title.to_lowercase()],
            aspect_ratio: None,
            slot_count: None,
            duration_sec: None,
            license: "local_builtin".to_string(),
            favorite: favorites.contains(id),
            niche_score: 0,
            niche_matched: false,
            preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": bg, "borderHex": border, "pill": "LOOK" }),
        });
    }
    out
}

pub(super) fn collect_templates_and_bricks(
    favorites: &HashSet<String>,
    include_templates: bool,
    include_bricks: bool,
) -> Vec<StudioCatalogItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::<String>::new();

    if let Ok(catalog) = super::load_template_catalog() {
        for manifest in catalog.visible_manifests() {
            let ar = manifest.supported_aspect_ratios.first().cloned();
            let dur = manifest.duration_seconds_default as f64;
            let tags: Vec<String> = manifest
                .tone_tags
                .iter()
                .chain(manifest.intent_tags.iter())
                .cloned()
                .collect();
            let non_backdrop_tracks: Vec<_> = manifest
                .timeline_recipe
                .tracks
                .iter()
                .filter(|t| !super::is_backdrop_track_name(&t.name))
                .collect();

            if include_templates {
                let id = format!("template:{}", manifest.id);
                if seen.insert(id.clone()) {
                    out.push(StudioCatalogItem {
                        id: id.clone(),
                        domain: CatalogDomain::Templates.as_str().to_string(),
                        category: manifest.category.clone(),
                        title: manifest.name.clone(),
                        subtitle: format!("{} · {}s", ar.as_deref().unwrap_or("16:9"), dur),
                        tags: tags.clone(),
                        aspect_ratio: ar.clone(),
                        slot_count: Some(manifest.timeline_recipe.clips.len().max(non_backdrop_tracks.len())),
                        duration_sec: Some(dur),
                        license: "local_builtin".to_string(),
                        favorite: favorites.contains(&id),
                        niche_score: 0,
                        niche_matched: false,
                        preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#1E293B", "borderHex": "#38BDF8", "pill": ar.as_deref().unwrap_or("16:9") }),
                    });
                }
            }

            if include_bricks {
                for track in non_backdrop_tracks {
                    let clip_count = manifest
                        .timeline_recipe
                        .clips
                        .iter()
                        .filter(|c| c.track == track.name)
                        .count();
                    if clip_count == 0 {
                        continue;
                    }
                    let brick_id = format!("brick:{}:{}", manifest.id, track.name);
                    if seen.insert(brick_id.clone()) {
                        out.push(StudioCatalogItem {
                            id: brick_id.clone(),
                            domain: CatalogDomain::TemplateBricks.as_str().to_string(),
                            category: manifest.category.clone(),
                            title: format!("{} · {}", manifest.name, track.name),
                            subtitle: format!("{clip_count} clips · {dur}s"),
                            tags: tags.clone(),
                            aspect_ratio: ar.clone(),
                            slot_count: Some(clip_count),
                            duration_sec: Some(dur),
                            license: "local_builtin".to_string(),
                            favorite: favorites.contains(&brick_id),
                            niche_score: 0,
                            niche_matched: false,
                            preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#0F172A", "borderHex": "#818CF8", "pill": track.name }),
                        });
                    }
                }
            }
        }
    }

    if include_templates {
        let entries = search_catalog_at(
            &crate::editing_studio::template_catalog_db::templates_catalog_db_path().unwrap_or_default(),
            None, None, None, 0, 40,
        )
        .map(|r| r.items)
        .unwrap_or_default();

        for entry in entries {
            let id = format!("template:{}", entry.id);
            if !seen.insert(id.clone()) {
                continue;
            }
            let ar = entry.supported_aspect_ratios.first().cloned();
            let dur = entry.duration_seconds_default as f64;
            let tags: Vec<String> = entry.tone_tags.iter().chain(entry.intent_tags.iter()).cloned().collect();
            let slots = if entry.has_media_slots { Some(1) } else { None };
            out.push(StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::Templates.as_str().to_string(),
                category: entry.category.clone(),
                title: entry.name.clone(),
                subtitle: format!("{} · {}s", ar.as_deref().unwrap_or("16:9"), dur),
                tags,
                aspect_ratio: ar.clone(),
                slot_count: slots,
                duration_sec: Some(dur),
                license: "local_builtin".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#1E293B", "borderHex": "#38BDF8", "pill": ar.as_deref().unwrap_or("16:9") }),
            });
        }
    }

    out
}

use super::sfx_pack::sfx_catalog;

pub(super) fn collect_audio_sfx(favorites: &HashSet<String>) -> Vec<StudioCatalogItem> {
    sfx_catalog()
        .iter()
        .map(|s| {
            let id = format!("sfx:{}", s.slug);
            StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::AudioSfx.as_str().to_string(),
                category: s.category.to_string(),
                title: s.title.to_string(),
                subtitle: s.subtitle.to_string(),
                tags: s.tags.iter().map(|t| (*t).to_string()).collect(),
                aspect_ratio: None,
                slot_count: None,
                duration_sec: Some(s.duration_sec),
                license: "cc0_procedural".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#0F172A", "borderHex": "#38BDF8", "pill": s.pill }),
            }
        })
        .collect()
}

/// Actifs du Coffre Cloud décrits par le manifeste local. Aucun réseau : sans manifeste lisible,
/// la liste est vide et `vault status` explique pourquoi.
pub(super) fn collect_vault_assets(favorites: &HashSet<String>) -> Vec<StudioCatalogItem> {
    VaultPaths::desktop()
        .map(|paths| collect_vault_assets_at(&paths, favorites))
        .unwrap_or_default()
}

pub(super) fn collect_vault_assets_at(
    paths: &VaultPaths,
    favorites: &HashSet<String>,
) -> Vec<StudioCatalogItem> {
    let Ok(Some(index)) = manifest::load_local_manifest(&paths.manifest()) else {
        return Vec::new();
    };
    let cached = cache::cached_file_names(paths.root());
    index
        .assets
        .into_iter()
        .map(|entry| {
            let id = format!("{CATALOG_PREFIX}{}", entry.slug);
            let is_cached =
                cached.contains(&cache::cache_file_name(&entry.sha256, &entry.extension));
            let mut style = safe_preview_style(entry.preview_style.as_ref());
            if style.get("pill").is_none() {
                style["pill"] = json!(entry.extension.to_uppercase());
            }
            style["vaultCached"] = json!(is_cached);
            style["vaultSizeBytes"] = json!(entry.size_bytes);
            style["vaultProvider"] = json!(entry.source.provider_slug());
            style["vaultSha256"] = json!(entry.sha256);
            StudioCatalogItem {
                favorite: favorites.contains(&id),
                id,
                domain: entry.domain,
                category: entry.category,
                title: entry.title,
                subtitle: entry.subtitle,
                tags: entry.tags,
                aspect_ratio: entry.aspect_ratio,
                slot_count: None,
                duration_sec: entry.duration_sec,
                license: entry.license,
                niche_score: 0,
                niche_matched: false,
                preview_style: style,
            }
        })
        .collect()
}

/// L'interface pose ces valeurs dans un attribut `style` : on ne garde que des couleurs et des
/// dégradés simples, jamais une adresse distante.
fn safe_preview_style(raw: Option<&Value>) -> Value {
    let mut style = json!({});
    let text = |key: &str| raw.and_then(|value| value.get(key)).and_then(Value::as_str);
    for key in ["colorHex", "bgHex", "borderHex"] {
        if let Some(hex) = text(key).filter(|value| {
            matches!(value.len(), 4 | 7 | 9)
                && value.starts_with('#')
                && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
        }) {
            style[key] = json!(hex);
        }
    }
    if let Some(gradient) = text("gradientHex").filter(|value| {
        value.len() <= 200
            && value.starts_with("linear-gradient(")
            && !value.to_ascii_lowercase().contains("url")
            && !value.contains([';', '\\'])
    }) {
        style["gradientHex"] = json!(gradient);
    }
    if let Some(pill) = text("pill").filter(|value| (1..=24).contains(&value.chars().count())) {
        style["pill"] = json!(pill);
    }
    style
}

/// Ajoute les actifs du Coffre au résultat, filtrés par domaine et sans identifiant en double.
pub(super) fn merge_vault_assets(
    all: &mut Vec<StudioCatalogItem>,
    vault_items: Vec<StudioCatalogItem>,
    domain_filter: Option<&str>,
) {
    let mut seen: HashSet<String> = all.iter().map(|item| item.id.clone()).collect();
    all.extend(vault_items.into_iter().filter(|item| {
        domain_filter.is_none_or(|domain| domain == item.domain) && seen.insert(item.id.clone())
    }));
}

pub(super) fn collect_subprojects(
    project_id: Option<&str>,
    favorites: &HashSet<String>,
) -> Vec<StudioCatalogItem> {
    list_subprojects(project_id)
        .unwrap_or_default()
        .into_iter()
        .map(|s| {
            let id = format!("subproject:{}", s.subproject_id);
            let dur = (s.duration_us as f64 / 1_000_000.0).max(0.1);
            StudioCatalogItem {
                id: id.clone(),
                domain: CatalogDomain::Subprojects.as_str().to_string(),
                category: "Sous-projets".to_string(),
                title: s.name,
                subtitle: format!("{} clips · {:.1}s", s.clip_count, dur),
                tags: vec!["subproject".into(), "composé".into()],
                aspect_ratio: Some(s.aspect_ratio),
                slot_count: Some(s.clip_count),
                duration_sec: Some(dur),
                license: "project_local".to_string(),
                favorite: favorites.contains(&id),
                niche_score: 0,
                niche_matched: false,
                preview_style: json!({ "colorHex": "#F8FAFC", "bgHex": "#1E293B", "borderHex": "#22C55E", "pill": format!("{} clips", s.clip_count) }),
            }
        })
        .collect()
}
