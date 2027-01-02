//! Générateur déterministe des grilles d'analyse Cloud (`mission.md`, `rubricSha256`)
//! et des prompts de lot pour la File Cloud (SSOT synchronisé avec `validate.rs`).

use super::assembly::VisionPass;
use super::contract::{
    AudioBreakdown, EvidenceKind, FabricationKind, FindingSeverity, HookSecondEntry, MissionKind,
    MissionVideoRef, NarrativeSummary, PartKind, RetentionBreakdown, ShotBreakdown, ShotFinding,
    StyleBreakdown, SurpassMatrixEntry, UnknownDeclaration, VISION_SCHEMA_VERSION,
    VerticalShortNotes, ViewingMeta, VisionCorrectionItem, VisionReportPartPayload,
};
use super::facts::LocalVideoFacts;
use super::sha256_hex;
use super::validate::{
    MAX_GAP_HOOK_MS, MAX_GAP_STANDARD_MS, MAX_UNKNOWN_RATIO, MIN_COVERAGE_RATIO,
};

pub const RUBRIC_VERSION: &str = "vision-rubric-v2";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltRubric {
    pub markdown: String,
    pub sha256: String,
}

/// Génère la grille de consignes envoyée au Cloud directement depuis les constantes
/// du validateur local : impossible de dériver du code.
pub fn build_mission_rubric(
    mission_id: &str,
    mission_kind: MissionKind,
    videos: &[MissionVideoRef],
    facts: &LocalVideoFacts,
) -> BuiltRubric {
    let mut md = String::new();
    md.push_str(&format!(
        "# Mission Vision `{mission_id}` ({} · {RUBRIC_VERSION})\n\n",
        mission_kind.as_str()
    ));
    md.push_str("## Principes absolus (Monétisation YPP & Inspiration sans clonage)\n");
    md.push_str("- Finalité : **Inspiration multi-références** pour produire mieux, jamais copier un créateur.\n");
    md.push_str("- Preuve obligatoire : chaque constat porte `evidence` (`seen` | `inferred` | `unknown`). Refuse de conclure si aucune image n'est vue.\n");
    md.push_str(&format!(
        "- Seuils de validation automatiques Rust : couverture >= {:.0} %, aucun trou > {:.1} s ({:.1} s dans le Hook 0–30 s), `unknown` justifié <= {:.0} %.\n",
        MIN_COVERAGE_RATIO * 100.0,
        MAX_GAP_STANDARD_MS as f64 / 1_000.0,
        MAX_GAP_HOOK_MS as f64 / 1_000.0,
        MAX_UNKNOWN_RATIO * 100.0
    ));
    if !facts.control_codes.is_empty() {
        md.push_str("- **Bande de preuve 24 px :** recopie exactement dans `viewing.controlCodesSeen` tous les codes de 4 caractères affichés sous l'image toutes les 10 s.\n");
    }
    if facts.is_vertical_short {
        md.push_str("- **Format vertical (TikTok/Short) :** renseigne obligatoirement `verticalNotes` (cadrage vertical, zones masquées, première seconde, boucle de fin).\n");
    }
    md.push('\n');

    md.push_str("## Vidéos de la mission\n");
    for video in videos {
        let loc = video
            .url
            .as_deref()
            .or(video.local_path.as_deref())
            .unwrap_or("(à joindre)");
        md.push_str(&format!(
            "- `{}` ({}, {}, {}) : {} — `{}`\n",
            video.video_ref,
            video.source_kind.as_str(),
            if video.is_our_video { "notre vidéo" } else { "référence" },
            if video.duration_ms > 0 {
                format!("{} ms", video.duration_ms)
            } else {
                "durée à relever".to_owned()
            },
            video.label,
            loc
        ));
    }
    md.push('\n');

    md.push_str("## Liste fermée des outils locaux autorisés (`tool` / `localTool`)\n");
    md.push_str(&facts.allowed_tools.join(", "));
    md.push_str("\n\n");

    md.push_str(FIELD_GUIDE);
    let example_tool = facts
        .allowed_tools
        .first()
        .map_or("timeline_edit", String::as_str);
    let example_ref = videos.first().map_or("video_1", |v| v.video_ref.as_str());
    let example = example_report_part(mission_id, example_ref, example_tool);
    md.push_str("\n## Exemple exact d'une tranche courte (la forme est à respecter, pas le contenu)\n```json\n");
    md.push_str(&serde_json::to_string_pretty(&example).unwrap_or_default());
    md.push_str("\n```\n");

    let sha256 = sha256_hex(md.as_bytes());
    BuiltRubric { markdown: md, sha256 }
}

/// Une mission du lot, avec ce qu'il reste à produire et les fichiers à joindre.
#[derive(Clone, Debug)]
pub struct ChatMissionInput {
    pub mission_id: String,
    pub mission_kind: MissionKind,
    pub videos: Vec<MissionVideoRef>,
    pub rubric: BuiltRubric,
    pub missing_passes: Vec<VisionPass>,
    /// `(videoRef, nom du fichier dans a_joindre/)`
    pub attachments: Vec<(String, String)>,
}

/// Construit le prompt prêt à copier dans Gemini Web pour un petit lot (1 à 3 missions).
pub fn build_chat_batch_prompt(
    batch_index: usize,
    total_batches: usize,
    missions: &[ChatMissionInput],
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Traite ce lot Vision ({batch_index}/{total_batches}) selon les directives strictes ci-dessous.\n"
    ));
    out.push_str(
        "Dépose **un fichier `.json` par vidéo/tranche dès qu'il est prêt** dans le dossier Google Drive `_vision_inbox/` (nommage `<missionId>__<videoRef>__<partKey>.json`, ou archive `.zip` de ces `.json`). Ne modifie jamais `missionId` ni `videoRef`.\n\n",
    );
    for mission in missions {
        out.push_str(&format!(
            "---\n### Mission `{}` ({})\n",
            mission.mission_id,
            mission.mission_kind.as_str()
        ));
        for v in &mission.videos {
            if let Some(url) = v.url.as_deref().filter(|u| !u.trim().is_empty()) {
                out.push_str(&format!("- URL : {url} (`{}`)\n", v.video_ref));
            }
            let files: Vec<&str> = mission
                .attachments
                .iter()
                .filter(|(video_ref, _)| *video_ref == v.video_ref)
                .map(|(_, name)| name.as_str())
                .collect();
            if !files.is_empty() {
                out.push_str(&format!(
                    "- Fichier(s) joint(s) pour `{}` : `{}`\n",
                    v.video_ref,
                    files.join("`, `")
                ));
            }
            if files.len() > 1 {
                out.push_str("  - La vidéo est coupée en morceaux qui se suivent : donne toujours le temps écrit sur la bande `TC` du bas, compté depuis le début de la vidéo entière.\n");
            }
        }
        out.push_str(&format!("- `rubricSha256`: `{}`\n", mission.rubric.sha256));
        out.push_str("\n**Tranches à produire (toutes : la mission reste ouverte tant qu'il en manque une) :**\n");
        for pass in &mission.missing_passes {
            let range = if pass.range_end_ms > 0 {
                format!("{}..{} ms", pass.range_start_ms, pass.range_end_ms)
            } else {
                "toute la vidéo (mets sa vraie durée dans `rangeEndMs`)".to_owned()
            };
            out.push_str(&format!(
                "- `videoRef`: `{}` · `partKey`: `{}` · `partKind`: `{}` · plage : {range}\n",
                pass.video_ref,
                pass.part_key,
                pass.part_kind.as_str()
            ));
        }
        out.push('\n');
        out.push_str(&mission.rubric.markdown);
        out.push('\n');
    }
    out
}

/// Construit un micro-prompt ciblé uniquement sur les plages manquantes ou rejetées.
/// Construit le fichier `INSTRUCTIONS.md` autonome déposé dans `_vision_outbox/<projectId>/`
/// pour que n'importe quel chat Cloud vierge comprenne immédiatement le protocole complet
/// (lecture vidéo + storyboard + grille anti-rapport creux + dépôt dans `_vision_inbox/`).
pub fn build_outbox_instructions_markdown(
    mission_id: &str,
    project_id: &str,
    project_title: &str,
    mission_kind: MissionKind,
    resolution_px: u32,
    has_storyboard_zip: bool,
    rubric: &BuiltRubric,
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Cloud Review Pack · `{project_title}` (`{project_id}`)

"
    ));
    out.push_str("## Mode d'emploi autonome (pour tout agent Cloud, même dans un chat vierge)
");
    out.push_str(&format!(
        "- **Mission :** `{mission_id}` (`{}`)
",
        mission_kind.as_str()
    ));
    out.push_str(&format!(
        "- **Rubric SHA-256 :** `{}` (`{RUBRIC_VERSION}`)
",
        rubric.sha256
    ));
    out.push_str(&format!(
        "- **Fichiers présents dans ce dossier `_vision_outbox/{project_id}/` :**
"
    ));
    out.push_str(&format!(
        "  1. `preview.mp4` — aperçu léger `{resolution_px}p` (15 ips, audio mono 64 kbit/s) avec bande de preuve 24 px incrustée toutes les 10 s.
"
    ));
    if has_storyboard_zip {
        out.push_str("  2. `storyboard.zip` — planches haute netteté frame par frame + manifeste des plans (pour vérifier textes fins, cadrages et synchro voix/image).
");
    } else {
        out.push_str("  2. *(Pas de `storyboard.zip` joint sur cet envoi — s'appuyer sur `preview.mp4`.)*
");
    }
    out.push_str("  3. `manifest.json` — métadonnées exactes (durée, révision, empreintes SHA-256, statut `ready`).

");
    out.push_str("## Où déposer votre rapport de retour (boucle fermée automatique)
");
    out.push_str("- Déposez **un fichier `.json` valide** (ou une archive `.zip` de `.json`) directement dans le dossier Google Drive **`_vision_inbox/`**.
");
    out.push_str(&format!(
        "- Nom de fichier attendu : `{mission_id}__<videoRef>__<partKey>.json`.
"
    ));
    out.push_str("- Ne modifiez jamais `missionId`, `videoRef` ni `rubricSha256`.
");
    out.push_str("- Dès que Track Content Desktop ingère et accepte le rapport, il purge automatiquement les binaires lourds de `_vision_outbox/` pour préserver le quota Google Drive.

");
    out.push_str("---

");
    out.push_str(&rubric.markdown);
    out
}

pub fn build_targeted_retry_prompt(
    mission_id: &str,
    video_ref: &str,
    part_kind: PartKind,
    missing_ranges_ms: &[(i64, i64)],
    reasons: &[String],
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Complément ciblé requis pour mission `{mission_id}` · vidéo `{video_ref}` ({}).\n",
        part_kind.as_str()
    ));
    out.push_str("Ne réécris pas les tranches déjà validées. Produis uniquement le JSON manquant pour les plages suivantes :\n");
    for (s, e) in missing_ranges_ms {
        out.push_str(&format!(
            "- {:.1} s → {:.1} s (`{s}`..`{e}` ms)\n",
            *s as f64 / 1_000.0,
            *e as f64 / 1_000.0
        ));
    }
    if !reasons.is_empty() {
        out.push_str("\nPoints à corriger :\n");
        for reason in reasons {
            out.push_str(&format!("- {reason}\n"));
        }
    }
    out.push_str(&format!(
        "\nDépose le fichier dans `_vision_inbox/{mission_id}__retry_{}.json`.\n",
        part_kind.as_str()
    ));
    out
}

const FIELD_GUIDE: &str = "\
## Structure JSON attendue (`vision-report-part.v1`)
Un objet JSON strict par tranche, noms de champs exacts, sans texte autour. Tous les temps sont en millisecondes depuis le début de la vidéo entière, même pour une tranche du milieu.

- `schemaVersion` : `1`. `missionId`, `videoRef`, `partKey` : recopiés sans changement.
- `partKind` : `global` | `hook` | `slice` | `synthesis`. `partKey` : `00-global`, `01-hook`, `tranche-XXXX-YYYY` (secondes) ou `99-synthese`.
- `rangeStartMs`, `rangeEndMs` : plage réellement regardée.
- `viewing` : `model`, `rangesMs` ([[début, fin]]), `fpsSampled`, `audioHeard` (true/false), `controlCodesSeen`.
- `narrative` : `promise`, `acts` (liste), `continuousSummary` (résumé suivi et détaillé de la plage).
- `hookSeconds` : UNE entrée par seconde de 0 à 30 s, avec `second`, `visual`, `onScreenText`, `voice`, `sound`, `openQuestion`.
- `shots` : TOUS les plans, sans trou, avec `id`, `startMs`, `endMs`, `fabrication`, `framing`, `subject`, `camera`, `motion`, `onScreenText` (liste), `transition`, `sounds` (liste), `role`, `evidence`, `finding` (objet ou null : `severity`, `why`, `change`, `tool`, `acceptance`).
- `audio` : `voicePacingNotes`, `musicCues`, `sfxCues`. `style` : `fontsImpression`, `palette`, `density`, `focalPointDiscipline`.
- `retention` : `openLoops`, `closedLoops`, `rehooks`, `weakMoments`.
- `surpassEntries` (vidéos de référence, 1 mécanisme distinctif max par créateur) : `mechanism`, `sourceCreator`, `sourceVideoRef`, `timecodeSec`, `whyItRetains`, `weaknessToBeat`, `ourUpgrade`, `localTool`, `acceptance`.
- `corrections` (notre vidéo) : `startMs`, `endMs`, `severity`, `observation`, `reason`, `exactChange`, `tool`, `acceptance`, `targetKind`.
- `unknowns` : `topic`, `reason` (obligatoire dès qu'un plan est `unknown`).
- `verticalNotes` (format vertical) : `framingVertical`, `maskedSafeZones`, `firstSecondHook`, `endingLoop`.

Valeurs fermées :
- `fabrication` : `filmed` | `ai_generated` | `code` (animation, motion design) | `three_d` | `screen_capture` | `archive` | `mixed`
- `evidence` : `seen` | `inferred` | `unknown`
- `severity` : `P0` (bloquant) | `P1` (important) | `P2` (finition)
- `tool` / `localTool` : uniquement un nom de la liste fermée ci-dessus
";

/// Exemple construit avec les vrais types : la consigne ne peut pas s'écarter du lecteur Rust.
pub fn example_report_part(mission_id: &str, video_ref: &str, tool: &str) -> VisionReportPartPayload {
    VisionReportPartPayload {
        schema_version: VISION_SCHEMA_VERSION,
        mission_id: mission_id.to_owned(),
        video_ref: video_ref.to_owned(),
        part_key: "tranche-0030-0036".to_owned(),
        part_kind: PartKind::Slice,
        range_start_ms: 30_000,
        range_end_ms: 36_000,
        project_folder_id: None,
        source_fingerprint: None,
        viewing: ViewingMeta {
            model: "nom-du-modele".into(),
            ranges_ms: vec![[30_000, 36_000]],
            fps_sampled: 2.0,
            audio_heard: true,
            control_codes_seen: vec!["K7QD".into()],
        },
        narrative: Some(NarrativeSummary {
            promise: "Montrer quel outil coûte le moins cher sur 10 000 tâches".into(),
            acts: vec!["Le test chiffré commence".into()],
            continuous_summary: "La voix annonce le test, puis la facture apparaît et le montant monte.".into(),
        }),
        hook_seconds: vec![HookSecondEntry {
            second: 0,
            visual: "Facture en gros plan, doigt pointé sur le total".into(),
            on_screen_text: "129 $".into(),
            voice: "Cette facture m'a fait changer d'outil.".into(),
            sound: "impact grave".into(),
            open_question: "Quel outil a-t-il choisi ?".into(),
        }],
        shots: vec![
            ShotBreakdown {
                id: "p014".into(),
                start_ms: 30_000,
                end_ms: 33_200,
                fabrication: FabricationKind::ScreenCapture,
                framing: "gros plan sur la page des tarifs".into(),
                subject: "Ligne « 10 000 tâches » surlignée".into(),
                camera: "zoom avant lent, de 100 à 115 %".into(),
                motion: "surlignage jaune de gauche à droite en 600 ms".into(),
                on_screen_text: vec!["129 $ / mois".into()],
                transition: "coupe franche".into(),
                sounds: vec!["clic à 30,4 s".into()],
                role: "preuve".into(),
                evidence: EvidenceKind::Seen,
                finding: None,
            },
            ShotBreakdown {
                id: "p015".into(),
                start_ms: 33_200,
                end_ms: 36_000,
                fabrication: FabricationKind::Code,
                framing: "plan large, trois colonnes".into(),
                subject: "Comparatif des trois coûts mensuels".into(),
                camera: "fixe".into(),
                motion: "barres qui montent l'une après l'autre".into(),
                on_screen_text: vec!["n8n".into(), "Make".into(), "Zapier".into()],
                transition: "glissement vers la gauche".into(),
                sounds: vec!["montée à 33,3 s".into()],
                role: "contraste".into(),
                evidence: EvidenceKind::Seen,
                finding: Some(ShotFinding {
                    severity: FindingSeverity::P2,
                    why: "Les trois barres ont la même couleur".into(),
                    change: "Mettre la barre gagnante en couleur d'accent".into(),
                    tool: tool.to_owned(),
                    acceptance: "La barre gagnante se repère sans lire le texte".into(),
                }),
            },
        ],
        audio: Some(AudioBreakdown {
            voice_pacing_notes: "débit rapide, pause de 0,4 s avant le montant".into(),
            music_cues: vec!["nappe discrète depuis 30 s".into()],
            sfx_cues: vec!["clic à 30,4 s".into()],
        }),
        style: Some(StyleBreakdown {
            fonts_impression: "sans-serif épaisse, chiffres très grands".into(),
            palette: vec!["#0B1020".into(), "#FFD43B".into()],
            density: "deux éléments à l'écran au maximum".into(),
            focal_point_discipline: "un seul point d'attention par plan".into(),
        }),
        retention: Some(RetentionBreakdown {
            open_loops: vec!["30 s : « et le troisième va te surprendre »".into()],
            closed_loops: vec!["35 s : le coût de Zapier est donné".into()],
            rehooks: vec!["33 s : changement de décor".into()],
            weak_moments: vec!["34 à 36 s : image presque fixe".into()],
        }),
        surpass_entries: vec![SurpassMatrixEntry {
            mechanism: "Facture réelle montrée avant l'explication".into(),
            source_creator: "Nom du créateur".into(),
            source_video_ref: video_ref.to_owned(),
            timecode_sec: 30,
            why_it_retains: "La preuve arrive avant la promesse".into(),
            weakness_to_beat: "Le montant reste illisible sur téléphone".into(),
            our_upgrade: "Isoler le montant et l'agrandir en plein écran".into(),
            local_tool: tool.to_owned(),
            acceptance: "Montant lisible à 360p".into(),
        }],
        corrections: vec![VisionCorrectionItem {
            start_ms: 34_000,
            end_ms: 36_000,
            severity: FindingSeverity::P1,
            observation: "Deux secondes sans mouvement".into(),
            reason: "Risque de décrochage avant l'acte suivant".into(),
            exact_change: "Animer l'écart entre les deux premiers coûts à 34,5 s".into(),
            tool: tool.to_owned(),
            acceptance: "Aucun plan fixe de plus de 1,5 s entre 33 et 36 s".into(),
            target_kind: "timeline_fix".into(),
        }],
        unknowns: vec![UnknownDeclaration {
            topic: "titre de la musique".into(),
            reason: "morceau non reconnaissable à l'oreille".into(),
        }],
        vertical_notes: Some(VerticalShortNotes {
            framing_vertical: "sujet centré dans le tiers haut".into(),
            masked_safe_zones: "texte bas couvert par les boutons".into(),
            first_second_hook: "montant visible dès la première image".into(),
            ending_loop: "la dernière image ramène à la première".into(),
        }),
    }
}
