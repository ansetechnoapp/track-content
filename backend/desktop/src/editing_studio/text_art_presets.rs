use super::composition::{
    Composition, CompositionSequence, CompositionTrack, TextAlignment, TextClip,
};
use super::text_audio::{
    BackgroundStyle, FrameStyle, OutlineStyle, ShadowStyle, TextRole, TextTreatment,
};

#[derive(Clone, Copy, Debug)]
pub struct TextArtPresetInfo {
    pub slug: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub sample_text: &'static str,
    pub color_hex: &'static str,
    pub font_size_px: f32,
    pub font_weight: u16,
    pub outline_hex: Option<&'static str>,
    pub outline_width: f32,
    pub shadow_hex: Option<&'static str>,
    pub bg_hex: Option<&'static str>,
    pub frame_hex: Option<&'static str>,
    pub radius_px: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EditorialTextTemplateInfo {
    pub slug: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub primary_text: &'static str,
    pub secondary_text: &'static str,
    pub primary_color: &'static str,
    pub secondary_color: &'static str,
    pub bg_hex: &'static str,
    pub accent_hex: &'static str,
}

const TEXT_ART_PRESETS: &[TextArtPresetInfo] = &[
    TextArtPresetInfo { slug: "art_gold_cinema", label: "Or Cinéma", description: "Titre doré à fort contraste et ombre portée cinéma", sample_text: "OR CINÉMA", color_hex: "#F5C451", font_size_px: 72.0, font_weight: 800, outline_hex: Some("#2A1B00"), outline_width: 2.5, shadow_hex: Some("#000000"), bg_hex: None, frame_hex: None, radius_px: 0.0 },
    TextArtPresetInfo { slug: "art_cyan_neon", label: "Néon Cyan", description: "Lueur cyan électrique sur fond sombre", sample_text: "NÉON CYAN", color_hex: "#22D3EE", font_size_px: 66.0, font_weight: 800, outline_hex: Some("#083344"), outline_width: 2.0, shadow_hex: Some("#06B6D4"), bg_hex: Some("#041621"), frame_hex: Some("#22D3EE"), radius_px: 10.0 },
    TextArtPresetInfo { slug: "art_press_red", label: "Flash Presse", description: "Cartouche rouge presse urgent", sample_text: "FLASH PRESSE", color_hex: "#FFFFFF", font_size_px: 56.0, font_weight: 800, outline_hex: None, outline_width: 0.0, shadow_hex: Some("#450A0A"), bg_hex: Some("#DC2626"), frame_hex: Some("#FCA5A5"), radius_px: 6.0 },
    TextArtPresetInfo { slug: "art_editorial_serif", label: "Éditorial Ivoire", description: "Typographie ivoire sobre pour documentaire", sample_text: "Éditorial Ivoire", color_hex: "#F8F4EA", font_size_px: 60.0, font_weight: 600, outline_hex: None, outline_width: 0.0, shadow_hex: Some("#111827"), bg_hex: Some("#111827"), frame_hex: None, radius_px: 8.0 },
    TextArtPresetInfo { slug: "art_highlight_marker", label: "Surligneur Jaune", description: "Encre noire sur bandeau jaune vif", sample_text: "FAIT MARQUANT", color_hex: "#111827", font_size_px: 58.0, font_weight: 800, outline_hex: None, outline_width: 0.0, shadow_hex: None, bg_hex: Some("#FACC15"), frame_hex: None, radius_px: 4.0 },
    TextArtPresetInfo { slug: "art_outline_bold", label: "Contour Épais", description: "Lettres blanches à contour noir épais", sample_text: "IMPACT DIRECT", color_hex: "#FFFFFF", font_size_px: 74.0, font_weight: 900, outline_hex: Some("#000000"), outline_width: 5.0, shadow_hex: Some("#000000"), bg_hex: None, frame_hex: None, radius_px: 0.0 },
    TextArtPresetInfo { slug: "art_glass_card", label: "Verre Sombre", description: "Carte translucide encadrée pour annotations", sample_text: "Analyse Studio", color_hex: "#F8FAFC", font_size_px: 52.0, font_weight: 700, outline_hex: None, outline_width: 0.0, shadow_hex: Some("#020617"), bg_hex: Some("#0F172A"), frame_hex: Some("#94A3B8"), radius_px: 14.0 },
    TextArtPresetInfo { slug: "art_terminal_green", label: "Terminal Code", description: "Style console vert phosphore", sample_text: ">_ SYSTEM_READY", color_hex: "#4ADE80", font_size_px: 48.0, font_weight: 700, outline_hex: None, outline_width: 0.0, shadow_hex: Some("#052E16"), bg_hex: Some("#030712"), frame_hex: Some("#22C55E"), radius_px: 6.0 },
    TextArtPresetInfo { slug: "art_amber_alert", label: "Alerte Ambre", description: "Signalétique ambre à bordure contrastée", sample_text: "POINT CRITIQUE", color_hex: "#FEF3C7", font_size_px: 54.0, font_weight: 800, outline_hex: Some("#451A03"), outline_width: 1.5, shadow_hex: Some("#000000"), bg_hex: Some("#B45309"), frame_hex: Some("#FBBF24"), radius_px: 8.0 },
    TextArtPresetInfo { slug: "art_minimal_shadow", label: "Minimal Ombre", description: "Texte épuré avec ombre douce", sample_text: "Minimal Ombre", color_hex: "#FFFFFF", font_size_px: 56.0, font_weight: 600, outline_hex: None, outline_width: 0.0, shadow_hex: Some("#000000"), bg_hex: None, frame_hex: None, radius_px: 0.0 },
];

const EDITORIAL_TEMPLATES: &[EditorialTextTemplateInfo] = &[
    EditorialTextTemplateInfo {
        slug: "tpl_chapter_card", label: "Carton Chapitre", description: "Badge numéro de chapitre + grand titre", primary_text: "CHAPITRE 01", secondary_text: "Le point de bascule", primary_color: "#FACC15", secondary_color: "#FFFFFF", bg_hex: "#0F172A", accent_hex: "#FACC15" },
    EditorialTextTemplateInfo {
        slug: "tpl_pull_quote", label: "Citation Presse", description: "Citation mise en exergue + attribution auteur", primary_text: "« Les données racontent ce que l'intuition ignore. »", secondary_text: "— Rapport d'enquête, 2026", primary_color: "#F8FAFC", secondary_color: "#CBD5E1", bg_hex: "#1E293B", accent_hex: "#38BDF8" },
    EditorialTextTemplateInfo {
        slug: "tpl_key_metric", label: "Chiffre Clé", description: "Valeur géante + légende explicative", primary_text: "+240 %", secondary_text: "Croissance mesurée sur 12 mois", primary_color: "#34D399", secondary_color: "#F1F5F9", bg_hex: "#064E3B", accent_hex: "#34D399" },
    EditorialTextTemplateInfo {
        slug: "tpl_source_archive", label: "Source & Archive", description: "Bandeau date + référence documentaire", primary_text: "ARCHIVE · 1998", secondary_text: "Source : Fonds documentaire public", primary_color: "#FDE68A", secondary_color: "#E2E8F0", bg_hex: "#1C1917", accent_hex: "#F59E0B" },
    EditorialTextTemplateInfo {
        slug: "tpl_lower_third", label: "Lower-Third Intervenant", description: "Nom de l'intervenant + fonction", primary_text: "Camille Laurent", secondary_text: "Directrice de recherche", primary_color: "#FFFFFF", secondary_color: "#93C5FD", bg_hex: "#0F172A", accent_hex: "#3B82F6" },
    EditorialTextTemplateInfo {
        slug: "tpl_breaking_alert", label: "Encadré Alerte", description: "Badge alerte + message synthétique", primary_text: "ALERTE", secondary_text: "Nouvelle donnée confirmée en direct", primary_color: "#FFFFFF", secondary_color: "#FEE2E2", bg_hex: "#991B1B", accent_hex: "#F87171" },
];

pub fn text_art_catalog() -> &'static [TextArtPresetInfo] {
    TEXT_ART_PRESETS
}

pub fn text_editorial_templates() -> &'static [EditorialTextTemplateInfo] {
    EDITORIAL_TEMPLATES
}

fn ensure_text_track_id(comp: &mut Composition) -> String {
    if let Some(existing) = comp
        .tracks
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case("Texte"))
    {
        return existing.track_id.clone();
    }
    let track_id = format!("track_text_{}", comp.tracks.len() + 1);
    comp.tracks.push(CompositionTrack {
        track_id: track_id.clone(), name: "Texte".to_owned(), locked: false, visible: true, muted: false });
    track_id
}

fn next_text_clip_id(comp: &Composition, prefix: &str) -> String {
    let mut index = comp.text_clips.len() + 1;
    loop {
        let candidate = format!("{prefix}_{index}");
        if !comp.text_clips.iter().any(|c| c.clip_id == candidate) {
            return candidate;
        }
        index += 1;
    }
}

pub fn apply_text_art_preset(
    comp: &mut Composition, slug: &str, start_us: i64,
) -> Result<String, String> {
    let normalized = slug.trim().strip_prefix("text_art:").unwrap_or(slug.trim());
    let preset = TEXT_ART_PRESETS
        .iter()
        .find(|p| p.slug == normalized)
        .ok_or_else(|| format!("Style texte ART inconnu : '{slug}'."))?;

    let track_id = ensure_text_track_id(comp);
    let clip_id = next_text_clip_id(comp, "text_art");
    let clip = TextClip {
        clip_id: clip_id.clone(),
        track_id, start_us: start_us.max(0), duration_us: 3_000_000, text: preset.sample_text.to_owned(), font_size_px: preset.font_size_px, color_hex: preset.color_hex.to_owned(), x_percent: 50.0, y_percent: 50.0, alignment: TextAlignment::Center, bold: preset.font_weight >= 700, box_style: None };

    let treatment = TextTreatment {
        clip_id: clip_id.clone(), role: TextRole::Graphic, font_family: None, font_weight: preset.font_weight, line_height: 1.08, letter_spacing_px: 0.5, max_width_percent: 82.0, wrap: true, outline: preset.outline_hex.map(|hex| OutlineStyle {
            color_hex: hex.to_owned(), width_px: preset.outline_width,
        }), shadow: preset.shadow_hex.map(|hex| ShadowStyle {
            color_hex: hex.to_owned(), blur_px: 10.0, offset_x_px: 2.0, offset_y_px: 3.0,
        }), background: preset.bg_hex.map(|hex| BackgroundStyle {
            color_hex: hex.to_owned(), padding_x_px: 22.0, padding_y_px: 12.0, radius_px: preset.radius_px,
        }), frame: preset.frame_hex.map(|hex| FrameStyle {
            color_hex: hex.to_owned(), width_px: 2.0, radius_px: preset.radius_px, padding_px: 10.0,
        }) };

    comp.text_clips.push(clip);
    comp.text_audio.treatments.push(treatment);
    Ok(clip_id)
}

pub fn apply_editorial_text_template(
    comp: &mut Composition, slug: &str, start_us: i64,
) -> Result<Vec<String>, String> {
    let normalized = slug.trim().strip_prefix("text_tpl:").unwrap_or(slug.trim());
    let tpl = EDITORIAL_TEMPLATES
        .iter()
        .find(|t| t.slug == normalized)
        .ok_or_else(|| format!("Modèle éditorial texte inconnu : '{slug}'."))?;

    let start = start_us.max(0);
    let track_id = ensure_text_track_id(comp);
    let primary_id = next_text_clip_id(comp, "tpl_primary");
    comp.text_clips.push(TextClip {
        clip_id: primary_id.clone(), track_id: track_id.clone(), start_us: start, duration_us: 4_000_000, text: tpl.primary_text.to_owned(), font_size_px: 46.0, color_hex: tpl.primary_color.to_owned(), x_percent: 50.0, y_percent: 42.0, alignment: TextAlignment::Center, bold: true, box_style: None });
    comp.text_audio.treatments.push(
        TextTreatment {
            clip_id: primary_id.clone(), role: TextRole::Graphic, font_family: None, font_weight: 800, line_height: 1.1, letter_spacing_px: 0.4, max_width_percent: 80.0, wrap: true, outline: None, shadow: Some(ShadowStyle {
                color_hex: "#000000".to_owned(), blur_px: 8.0, offset_x_px: 1.0, offset_y_px: 2.0,
            }), background: Some(BackgroundStyle {
                color_hex: tpl.bg_hex.to_owned(), padding_x_px: 20.0, padding_y_px: 10.0, radius_px: 8.0,
            }), frame: Some(FrameStyle {
                color_hex: tpl.accent_hex.to_owned(), width_px: 2.0, radius_px: 8.0, padding_px: 10.0,
            }),
        },
    );

    let secondary_id = next_text_clip_id(comp, "tpl_secondary");
    comp.text_clips.push(TextClip {
        clip_id: secondary_id.clone(),
        track_id, start_us: start, duration_us: 4_000_000, text: tpl.secondary_text.to_owned(), font_size_px: 34.0, color_hex: tpl.secondary_color.to_owned(), x_percent: 50.0, y_percent: 58.0, alignment: TextAlignment::Center, bold: false, box_style: None });
    comp.text_audio.treatments.push(
        TextTreatment {
            clip_id: secondary_id.clone(), role: TextRole::Subtitle, font_family: None, font_weight: 600, line_height: 1.15, letter_spacing_px: 0.2, max_width_percent: 78.0, wrap: true, outline: None, shadow: Some(ShadowStyle {
                color_hex: "#000000".to_owned(), blur_px: 6.0, offset_x_px: 1.0, offset_y_px: 1.0,
            }), background: None, frame: None,
        },
    );

    let seq_id = format!("seq_{}_{}", tpl.slug, comp.sequences.len() + 1);
    let ids = vec![primary_id, secondary_id];
    comp.sequences.push(CompositionSequence {
        sequence_id: seq_id, name: tpl.label.to_owned(), clip_ids: ids.clone() });
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::catalog::apply_catalog_item_to_composition;
    use std::collections::HashSet;

    #[test]
    fn ten_art_presets_have_distinct_slugs_and_treatments() {
        let presets = text_art_catalog();
        assert_eq!(presets.len(), 10);
        let slugs: HashSet<&str> = presets.iter().map(|p| p.slug).collect();
        assert_eq!(slugs.len(), 10);

        let mut comp = Composition::blank("p1", "Test");
        for (idx, preset) in presets.iter().enumerate() {
            let clip_id = apply_text_art_preset(&mut comp, preset.slug, (idx as i64) * 1_000_000)
                .expect("preset should apply");
            assert!(comp.text_audio.treatments.iter().any(|t| t.clip_id == clip_id));
            let clip = comp.text_clips.iter().find(|c| c.clip_id == clip_id).unwrap();
            assert!(comp.tracks.iter().any(|t| t.track_id == clip.track_id));
        }
        assert_eq!(comp.text_clips.len(), 10);
    }

    #[test]
    fn six_editorial_templates_create_two_clips_and_sequence() {
        let templates = text_editorial_templates();
        assert_eq!(templates.len(), 6);
        for tpl in templates {
            let mut comp = Composition::blank("p1", "Test");
            let ids = apply_editorial_text_template(&mut comp, tpl.slug, 500_000)
                .expect("template should apply");
            assert_eq!(ids.len(), 2);
            assert_eq!(comp.text_clips.len(), 2);
            assert_eq!(comp.sequences.len(), 1);
            assert_eq!(comp.sequences[0].clip_ids, ids);
        }
    }

    #[test]
    fn unknown_slug_returns_error() {
        let mut comp = Composition::blank("p1", "Test");
        assert!(apply_text_art_preset(&mut comp, "unknown_art", 0).is_err());
        assert!(apply_editorial_text_template(&mut comp, "unknown_tpl", 0).is_err());
    }

    #[test]
    fn catalog_apply_delegates_text_art_and_editorial_template() {
        let mut comp = Composition::blank("p1", "Test");
        apply_catalog_item_to_composition(&mut comp, "text_art:art_gold_cinema", None, None)
            .expect("catalog text_art should apply");
        assert_eq!(comp.text_clips.len(), 1);

        apply_catalog_item_to_composition(&mut comp, "text_tpl:tpl_chapter_card", None, None)
            .expect("catalog text_tpl should apply");
        assert_eq!(comp.text_clips.len(), 3);
    }
}
