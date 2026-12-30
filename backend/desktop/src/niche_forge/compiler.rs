//! Compilateur déterministe du Gabarit de Plan à 19 micro-étapes.
//!
//! Architecture Storyboard Option B-bis (19 étapes conservées) :
//! - Étape 09 (`visual_shot_list`) = **Porte A** : Storyboard d'intention avant sourcing (0 € de quota).
//! - Étape 10 (`broll_and_archive_sourcing`) = Sourcing & acquisition des médias réels.
//! - Étape 11 (`visual_coverage_check`) = **Porte B** : Storyboard illustré, planches PNG, `audit-mark` frais
//!   et pause humaine optionnelle (`off | hook_only | full_board`) avant montage 30 fps (étape 12).
//! - Étapes 01, 12 et 15 exposent les commandes `vision` (cache niche, Hook 0–30 s, audit final A/B).
//! - Étapes 13 et 17 exposent `golden-show` / `golden-save` et `benchmark skill-proposals create` (Lot 2A).

use super::store::{ForgeContext, NicheForgeStore};
use super::store_skills::{validate_checks, validate_phase, validate_slug};
use super::{
    AutoCheckSpec, ForgeError, ForgeResult, NichePlanTemplate, NicheSkillRecord, NicheStyleProfile,
    PlanTemplateStep, database_error, normalize_keys, now_ms, serialization_error, text_between,
    text_list,
};
use crate::autopilot::DECISION_KINDS;
use crate::workspace_hub::ChannelRecord;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use uuid::Uuid;

/// `(stepKey, phase, titre, objectif, décision humaine requise)`.
type StepSeed = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
);

const STEP_SEEDS: [StepSeed; 19] = [
    (
        "idea_angle_selection",
        "ideation",
        "Choisir l'angle",
        "Faire valider l'angle éditorial parmi 2 à 3 options.",
        Some("choice"),
    ),
    (
        "project_brief_lock",
        "ideation",
        "Verrouiller le brief",
        "Figer promesse, durée cible et références du projet.",
        None,
    ),
    (
        "hook_draft",
        "script",
        "Rédiger l'accroche",
        "Écrire l'accroche selon la formule de hook du style.",
        None,
    ),
    (
        "script_full_draft",
        "script",
        "Écrire le script complet",
        "Produire le script narré complet suivant l'arc narratif.",
        None,
    ),
    (
        "script_beat_segmentation",
        "script",
        "Segmenter en beats",
        "Découper le script en beats de 2 à 6 secondes.",
        None,
    ),
    (
        "voice_generation_or_import",
        "audio",
        "Générer ou importer la voix",
        "Lancer audio voice status puis plan (oralAudit, Hook 15-20 s). Prioriser Gemini 3.8 TTS (`gemini-3.8-flash-tts`) si disponible : si voix chaîne absente, generate-batch 6 voix (max 10) en documentary_warm pour choix humain, puis purpose: full_narration.",
        Some("choice"),
    ),
    (
        "audio_silence_cleanup",
        "audio",
        "Nettoyer les silences",
        "Réduire les silences au-delà du seuil du style.",
        None,
    ),
    (
        "audio_lufs_mix",
        "audio",
        "Mixer au LUFS cible",
        "Normaliser le mix autour du LUFS cible de la niche.",
        None,
    ),
    (
        "visual_shot_list",
        "visuals",
        "Storyboard d'intention (Porte A)",
        "Découper toute la voix en plans storyboardés (actes, intentions, foyers, matières, diversité) avant tout sourcing coûteux.",
        None,
    ),
    (
        "broll_and_archive_sourcing",
        "visuals",
        "Sourcer B-roll et archives",
        "Réunir des médias libres de droits et composites couvrant chaque plan du storyboard.",
        None,
    ),
    (
        "visual_coverage_check",
        "visuals",
        "Storyboard illustré & auto-audit (Porte B)",
        "Remplacer toute carte de travail, générer les planches-contacts PNG (render-sheet), passer le Triple Auto-Audit (audit-mark) et respecter la pause humaine avant montage.",
        None,
    ),
    (
        "timeline_rough_cut",
        "assembly",
        "Monter le premier jet",
        "Transférer et assembler la timeline fidèlement au storyboard sans chevauchement de clips (vérifier storyboard drift et pilote Hook 0–30 s).",
        None,
    ),
    (
        "stage_25d_and_motion_pass",
        "assembly",
        "Passe 2.5D et motion",
        "Appliquer le monde et les animations de la grammaire visuelle (consulter golden-show si des exemples de style sont épinglés).",
        None,
    ),
    (
        "sfx_and_music_polish",
        "assembly",
        "Polir SFX et musique",
        "Ajuster ducking, SFX et musique selon la signature audio.",
        None,
    ),
    (
        "pacing_and_style_self_audit",
        "benchmark_audit",
        "Auto-audit de rythme et style",
        "Comparer la vidéo au style, au benchmark de la niche, aux écarts storyboard drift et à l'audit vidéo Vision.",
        None,
    ),
    (
        "human_segment_review",
        "benchmark_audit",
        "Revue humaine des segments",
        "Faire relire les segments signalés par l'audit.",
        Some("review_segment"),
    ),
    (
        "episode_postmortem_skill_upgrade",
        "benchmark_audit",
        "Post-mortem & évolution des Skills",
        "Capitaliser les échecs d'autoChecks, exemples visuels réussis et retours humains vers Skills / Propositions IA / Capability Lab.",
        None,
    ),
    (
        "thumbnail_variants_creation",
        "delivery",
        "Créer les miniatures",
        "Produire des variantes de miniature selon la formule du style.",
        Some("choice"),
    ),
    (
        "final_export_and_archive",
        "delivery",
        "Export final et archivage",
        "Exporter, archiver et obtenir l'accord final.",
        Some("unlock_gate"),
    ),
];

fn default_commands(step_key: &str, phase: &str) -> Vec<String> {
    if step_key == "idea_angle_selection" {
        return [
            "autopilot next-action",
            "creators summary",
            "niche-forge study-pack",
            "vision cache-status <channel-id>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "broll_and_archive_sourcing" {
        return [
            "editing-studio ai-video pool-status",
            "editing-studio skills show visual_research ai_video_hero_and_broll_pool",
            "editing-studio storyboard state <project-id>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "visual_shot_list" {
        return [
            "editing-studio skills show visual_research visual_production_director",
            "editing-studio visual-formats recommend --intent <intent> --domain <domain>",
            "editing-studio visual-formats list",
            "editing-studio storyboard upsert-plans <request.json>",
            "editing-studio storyboard check <project-id> --gate-a",
            "editing-studio storyboard state <project-id>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "visual_coverage_check" {
        return [
            "editing-studio storyboard check <project-id> --gate-b --for-transfer",
            "editing-studio storyboard render-sheet <project-id> --per-page 12 --width 1920",
            "editing-studio storyboard audit-mark <project-id> --note \"Muet:OK Rythme:OK Lookbook:OK\"",
            "editing-studio storyboard present <project-id>",
            "editing-studio storyboard require-approved <project-id>",
            "editing-studio storyboard animatic <project-id>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "timeline_rough_cut" {
        return [
            "editing-studio timeline preview <request.json>",
            "editing-studio storyboard drift <project-id>",
            "vision ensure <request.json>",
            "vision show <mission-id> --section hook",
            "autopilot run advance <project-id> <request.json>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "stage_25d_and_motion_pass" {
        return [
            "niche-forge style golden-show <example-id>",
            "editing-studio timeline preview <request.json>",
            "autopilot run advance <project-id> <request.json>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "pacing_and_style_self_audit" {
        return [
            "benchmark summary",
            "editing-studio storyboard drift <project-id>",
            "vision ensure <request.json>",
            "vision show <mission-id> --section corrections",
            "autopilot decisions request <project-id> <request.json>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "episode_postmortem_skill_upgrade" {
        return [
            "active-planner receipts <project-id>",
            "active-planner project-skills upsert <project-id> <request.json>",
            "active-planner project-skills promote <project-id> <skill-id> <request.json>",
            "benchmark skill-proposals create <request.json>",
            "niche-forge style golden-save <request.json>",
            "benchmark gaps upsert <request.json>",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    if step_key == "voice_generation_or_import" {
        return [
            "editing-studio audio voice status",
            "editing-studio audio voice plan <request.json>",
            "editing-studio audio voice generate-batch <request.json>",
            "editing-studio skills show audio human_voice_direction",
            "editing-studio skills show audio gemini_tts_voice",
        ]
        .iter()
        .map(|command| (*command).to_owned())
        .collect();
    }
    let commands: &[&str] = match phase {
        "ideation" => &[
            "autopilot next-action",
            "creators summary",
            "niche-forge study-pack",
        ],
        "script" => &[
            "niche-forge style get",
            "autopilot run advance <project-id> <request.json>",
        ],
        "audio" => &[
            "editing-studio timeline preview <request.json>",
            "autopilot run advance <project-id> <request.json>",
        ],
        "visuals" => &[
            "editing-studio timeline preview <request.json>",
            "autopilot run advance <project-id> <request.json>",
        ],
        "assembly" => &[
            "editing-studio timeline preview <request.json>",
            "autopilot run advance <project-id> <request.json>",
        ],
        "benchmark_audit" => &[
            "benchmark summary",
            "autopilot decisions request <project-id> <request.json>",
        ],
        _ => &[
            "autopilot decisions request <project-id> <request.json>",
            "autopilot run advance <project-id> <request.json>",
        ],
    };
    commands
        .iter()
        .map(|command| (*command).to_owned())
        .collect()
}

fn merge_allowed_commands(step_key: &str, phase: &str, skill: Option<&NicheSkillRecord>) -> Vec<String> {
    let defaults = default_commands(step_key, phase);
    let preserve_storyboard = matches!(
        step_key,
        "idea_angle_selection"
            | "visual_shot_list"
            | "visual_coverage_check"
            | "timeline_rough_cut"
            | "stage_25d_and_motion_pass"
            | "pacing_and_style_self_audit"
            | "episode_postmortem_skill_upgrade"
    );
    match skill {
        Some(skill) if !skill.allowed_commands.is_empty() && !preserve_storyboard => {
            skill.allowed_commands.clone()
        }
        Some(skill) if !skill.allowed_commands.is_empty() => {
            let mut merged = Vec::new();
            let mut seen = HashSet::new();
            for cmd in defaults.into_iter().chain(skill.allowed_commands.iter().cloned()) {
                if seen.insert(cmd.clone()) && merged.len() < 10 {
                    merged.push(cmd);
                }
            }
            merged
        }
        _ => defaults,
    }
}

fn check(kind: &str, operator: &str, value: Value, label: &str) -> AutoCheckSpec {
    AutoCheckSpec {
        kind: kind.to_owned(),
        operator: operator.to_owned(),
        value,
        label: label.to_owned(),
    }
}

struct Thresholds {
    max_static_span_sec: f64,
    target_lufs: f64,
    world_id: Option<String>,
}

fn thresholds(channel: &ChannelRecord, style: Option<&NicheStyleProfile>) -> Thresholds {
    match style {
        Some(style) => Thresholds {
            max_static_span_sec: style.pacing_rules.max_static_span_sec,
            target_lufs: style.audio_signature.target_lufs,
            world_id: style.visual_grammar.default_world_id.clone(),
        },
        None => Thresholds {
            max_static_span_sec: (f64::from(channel.dna.target_cut_interval_sec) * 1.3)
                .clamp(1.0, 30.0),
            target_lufs: f64::from(channel.dna.target_lufs),
            world_id: channel.dna.default_world_id.clone(),
        },
    }
}

fn style_checks(step_key: &str, limits: &Thresholds) -> Vec<AutoCheckSpec> {
    match step_key {
        "visual_shot_list" => vec![check(
            "storyboard_intention_ready",
            "eq",
            json!(true),
            "Porte A : Storyboard d'intention prêt (plans, matières, voix ≥ 95 %)",
        )],
        "visual_coverage_check" => vec![check(
            "storyboard_illustrated_audited",
            "eq",
            json!(true),
            "Porte B : Storyboard illustré, 0 carte de travail, planche PNG & audit-mark frais",
        )],
        "timeline_rough_cut" => vec![check(
            "max_static_span_sec",
            "lte",
            json!(limits.max_static_span_sec),
            &format!("Plan statique ≤ {} s", limits.max_static_span_sec),
        )],
        "audio_lufs_mix" => vec![check(
            "target_lufs_range",
            "range",
            json!([limits.target_lufs - 1.5, limits.target_lufs + 1.5]),
            &format!("LUFS dans {} ± 1,5", limits.target_lufs),
        )],
        "idea_angle_selection" => vec![check(
            "min_recent_niche_references",
            "gte",
            json!(3),
            "Au moins 3 références récentes de la niche",
        )],
        "stage_25d_and_motion_pass" => {
            let mut out = vec![check(
                "min_motion_animations",
                "gte",
                json!(6),
                "Au moins 6 clips animés distincts",
            )];
            if let Some(world) = limits.world_id.as_ref() {
                out.push(check(
                    "has_world_applied",
                    "eq",
                    json!(world),
                    &format!("Monde {world} appliqué"),
                ));
            } else {
                out.push(check(
                    "has_world_applied",
                    "exists",
                    json!(true),
                    "Monde visuel appliqué",
                ));
            }
            out
        }
        "sfx_and_music_polish" => vec![check(
            "min_audio_layers",
            "gte",
            json!(2),
            "Au moins 2 pistes audio actives (Voix + Musique/SFX)",
        )],
        "pacing_and_style_self_audit" => vec![
            check(
                "preview_contact_sheet_clean",
                "exists",
                json!(true),
                "Planche contact visuelle propre",
            ),
            check(
                "max_static_span_sec",
                "lte",
                json!(limits.max_static_span_sec),
                &format!("Plan statique ≤ {} s", limits.max_static_span_sec),
            ),
            check(
                "zero_clip_overlap",
                "eq",
                json!(true),
                "Aucun chevauchement de clips",
            ),
            check(
                "min_retention_score",
                "gte",
                json!(75),
                "Score de rétention ≥ 75/100",
            ),
            check(
                "zero_copyright_blockers",
                "eq",
                json!(true),
                "Zéro bloqueur droit d'auteur",
            ),
        ],
        "final_export_and_archive" => vec![
            check(
                "min_monetization_score",
                "gte",
                json!(80),
                "Score monétisation YPP ≥ 80/100",
            ),
            check(
                "zero_copyright_blockers",
                "eq",
                json!(true),
                "Zéro bloqueur droit d'auteur",
            ),
            check(
                "synthetic_disclosure_checked",
                "eq",
                json!(true),
                "Déclaration contenu synthétique IA vérifiée",
            ),
        ],
        "episode_postmortem_skill_upgrade" => vec![check(
            "non_empty_artifact",
            "exists",
            json!(true),
            "Résumé des leçons ou confirmation explicite « 0 dérive récurrente »",
        )],
        _ => Vec::new(),
    }
}

fn compile_auto(
    channel: &ChannelRecord,
    style: Option<&NicheStyleProfile>,
    skills: &[NicheSkillRecord],
) -> Vec<PlanTemplateStep> {
    let limits = thresholds(channel, style);
    STEP_SEEDS
        .iter()
        .enumerate()
        .map(|(index, (key, phase, title, objective, gate))| {
            let skill = skills
                .iter()
                .find(|skill| skill.slug == *key)
                .or_else(|| skills.iter().find(|skill| skill.phase == *phase));
            let mut checks = skill
                .map(|skill| skill.auto_checks.clone())
                .unwrap_or_default();
            let pause_after_storyboard = *key == "visual_coverage_check"
                && style.is_some_and(|s| s.review_policy.has_storyboard_pause());
            let effective_gate = if pause_after_storyboard {
                Some("review_segment")
            } else {
                *gate
            };
            for extra in style_checks(key, &limits) {
                if !checks.contains(&extra) {
                    checks.push(extra);
                }
            }
            if effective_gate.is_some()
                && !checks.iter().any(|c| c.kind == "human_decision_resolved")
            {
                checks.push(check(
                    "human_decision_resolved",
                    "eq",
                    json!(true),
                    "Décision humaine résolue",
                ));
            }
            PlanTemplateStep {
                step_key: (*key).to_owned(),
                order_index: index as u32 + 1,
                phase: (*phase).to_owned(),
                title: (*title).to_owned(),
                objective: (*objective).to_owned(),
                requires_human_gate: effective_gate.is_some(),
                decision_kind: effective_gate.map(str::to_owned),
                skill_slug: skill.map(|skill| skill.slug.clone()),
                allowed_commands: merge_allowed_commands(key, phase, skill),
                auto_checks: checks,
            }
        })
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct TemplateRequest {
    mode: Option<String>,
    title: Option<String>,
    steps: Vec<PlanTemplateStep>,
}

fn validate_single_template_step(mut step: PlanTemplateStep) -> ForgeResult<PlanTemplateStep> {
    step.step_key = validate_slug(&step.step_key, "stepKey")?;
    validate_phase(&step.phase)?;
    step.title = text_between(&step.title, 1, 100, "steps.title")?;
    step.objective = text_between(&step.objective, 0, 300, "steps.objective")?;
    if let Some(kind) = &step.decision_kind
        && !DECISION_KINDS.contains(&kind.as_str())
    {
        return Err(ForgeError::invalid(format!(
            "decisionKind inconnu : {kind}."
        )));
    }
    if let Some(slug) = step.skill_slug.take() {
        step.skill_slug = Some(validate_slug(&slug, "skillSlug")?);
    }
    step.allowed_commands =
        text_list(&step.allowed_commands, 10, 240, "steps.allowedCommands")?;
    step.auto_checks = validate_checks(step.auto_checks)?;
    Ok(step)
}

fn validate_custom(steps: Vec<PlanTemplateStep>) -> ForgeResult<Vec<PlanTemplateStep>> {
    if !(3..=32).contains(&steps.len()) {
        return Err(ForgeError::invalid(
            "steps : 3 à 32 étapes requises en mode custom.",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(steps.len());
    for (index, step) in steps.into_iter().enumerate() {
        let mut step = validate_single_template_step(step)?;
        if !seen.insert(step.step_key.clone()) {
            return Err(ForgeError::invalid(format!(
                "stepKey dupliqué : {}.",
                step.step_key
            )));
        }
        step.order_index = index as u32 + 1;
        out.push(step);
    }
    Ok(out)
}

impl NicheForgeStore {
    pub(super) fn template_for(
        &self,
        context: &ForgeContext,
    ) -> ForgeResult<Option<NichePlanTemplate>> {
        let row = self
            .database
            .connection
            .query_row(
                "SELECT template_id,account_id,channel_id,version,title,steps_json,
                 compiled_from_profile_version,created_at_ms,updated_at_ms
                 FROM niche_plan_templates WHERE account_id=?1 AND channel_id=?2",
                params![context.account_id, context.channel_id],
                |row| {
                    Ok((
                        NichePlanTemplate {
                            template_id: row.get(0)?,
                            account_id: row.get(1)?,
                            channel_id: row.get(2)?,
                            version: row.get(3)?,
                            title: row.get(4)?,
                            steps: Vec::new(),
                            compiled_from_profile_version: row.get(6)?,
                            created_at_ms: row.get(7)?,
                            updated_at_ms: row.get(8)?,
                        },
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(database_error)?;
        row.map(|(mut template, steps)| {
            template.steps = serde_json::from_str(&steps).map_err(serialization_error)?;
            Ok(template)
        })
        .transpose()
    }

    pub fn template_get(&self, channel_id: Option<&str>) -> ForgeResult<Option<NichePlanTemplate>> {
        let context = self.active_context(channel_id)?;
        self.template_for(&context)
    }

    pub fn compile_template(
        &mut self,
        channel_id: Option<&str>,
        payload: Option<&Value>,
    ) -> ForgeResult<NichePlanTemplate> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: TemplateRequest = match payload.filter(|value| !value.is_null()) {
            Some(payload) => {
                let mut normalized = normalize_keys(payload);
                if let Some(object) = normalized.as_object_mut() {
                    object.remove("channelId");
                }
                serde_json::from_value(normalized).map_err(|error| {
                    ForgeError::invalid(format!("Requête de gabarit invalide : {error}"))
                })?
            }
            None => TemplateRequest::default(),
        };
        let style = self.style_for(&context)?;
        let steps = match request.mode.as_deref().unwrap_or("auto") {
            "auto" => {
                let channel = self.channel_record(&context)?;
                let skills = self.skills_for(&context, None, true)?;
                compile_auto(&channel, style.as_ref(), &skills)
            }
            "custom" => validate_custom(request.steps)?,
            other => {
                return Err(ForgeError::invalid(format!(
                    "mode inconnu : {other}. Valeurs admises : auto, custom."
                )));
            }
        };
        let title = match request.title.as_deref() {
            Some(title) => text_between(title, 1, 120, "title")?,
            None => format!("Gabarit de plan — {}", context.channel_name),
        };
        let steps_json = serde_json::to_string(&steps).map_err(serialization_error)?;
        let profile_version = style.map_or(0, |style| style.version);
        let now = now_ms();
        let updated = self
            .database
            .connection
            .execute(
                "UPDATE niche_plan_templates SET version=version+1,title=?1,steps_json=?2,
                 compiled_from_profile_version=?3,updated_at_ms=?4
                 WHERE account_id=?5 AND channel_id=?6",
                params![
                    title,
                    steps_json,
                    profile_version,
                    now,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(database_error)?;
        if updated == 0 {
            self.database
                .connection
                .execute(
                    "INSERT INTO niche_plan_templates
                     (template_id,account_id,channel_id,version,title,steps_json,
                      compiled_from_profile_version,created_at_ms,updated_at_ms)
                     VALUES(?1,?2,?3,1,?4,?5,?6,?7,?7)",
                    params![
                        format!("tpl_{}", Uuid::new_v4().simple()),
                        context.account_id,
                        context.channel_id,
                        title,
                        steps_json,
                        profile_version,
                        now
                    ],
                )
                .map_err(database_error)?;
        }
        self.template_for(&context)?.ok_or_else(|| {
            ForgeError::new("template_not_found", "Le gabarit compilé est introuvable.")
        })
    }

    pub fn upsert_template_step(
        &mut self,
        channel_id: Option<&str>,
        step: PlanTemplateStep,
        after_step_key: Option<&str>,
    ) -> ForgeResult<(NichePlanTemplate, bool)> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let step = validate_single_template_step(step)?;
        let mut template = match self.template_for(&context)? {
            Some(existing) => existing,
            None => self.compile_template(Some(&context.channel_id), None)?,
        };
        let created;
        if let Some(pos) = template
            .steps
            .iter()
            .position(|existing| existing.step_key == step.step_key)
        {
            template.steps[pos] = step;
            created = false;
        } else {
            if template.steps.len() >= 32 {
                return Err(ForgeError::new(
                    "template_step_limit_reached",
                    "Un gabarit de niche ne peut dépasser 32 étapes.",
                ));
            }
            let insert_at = if let Some(anchor) = after_step_key.map(str::trim).filter(|s| !s.is_empty()) {
                let anchor_pos = template
                    .steps
                    .iter()
                    .position(|existing| existing.step_key == anchor)
                    .ok_or_else(|| {
                        ForgeError::new(
                            "step_not_found",
                            format!("Étape d'ancrage introuvable dans le gabarit : {anchor}."),
                        )
                    })?;
                anchor_pos + 1
            } else if let Some(last_same_phase) = template
                .steps
                .iter()
                .rposition(|existing| existing.phase == step.phase)
            {
                last_same_phase + 1
            } else {
                template.steps.len()
            };
            template.steps.insert(insert_at, step);
            created = true;
        }
        for (index, item) in template.steps.iter_mut().enumerate() {
            item.order_index = index as u32 + 1;
        }
        let steps_json = serde_json::to_string(&template.steps).map_err(super::serialization_error)?;
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE niche_plan_templates
                 SET version=version+1,steps_json=?1,updated_at_ms=?2
                 WHERE account_id=?3 AND channel_id=?4",
                params![steps_json, now, context.account_id, context.channel_id],
            )
            .map_err(database_error)?;
        let updated = self.template_for(&context)?.ok_or_else(|| {
            ForgeError::new("template_not_found", "Le gabarit mis à jour est introuvable.")
        })?;
        Ok((updated, created))
    }
}
