//! Keyboard-shortcut catalogue for `agent shortcuts`.
//!
//! The entries mirror the real handlers in `src/components/studio/`; `guard` states the
//! condition the handler checks before acting and `equivalent_command` names a
//! closed CLI command when one exists.

use super::print_json;
use serde_json::{Value, json};

struct Shortcut {
    keys: &'static str,
    context: &'static str,
    guard: &'static str,
    effect: &'static str,
    equivalent_command: Option<&'static str>,
    /// Why no CLI command reproduces this handler; set exactly when
    /// `equivalent_command` is `None`.
    exclusion_reason: Option<&'static str>,
}

const fn shortcut(
    keys: &'static str,
    context: &'static str,
    guard: &'static str,
    effect: &'static str,
    equivalent_command: Option<&'static str>,
) -> Shortcut {
    Shortcut {
        keys,
        context,
        guard,
        effect,
        equivalent_command,
        exclusion_reason: None,
    }
}

/// A shortcut that intentionally has no CLI equivalent: transient modal state,
/// a focused text composer, or a GUI-only save with its own conflict check.
const fn excluded(
    keys: &'static str,
    context: &'static str,
    guard: &'static str,
    effect: &'static str,
    reason: &'static str,
) -> Shortcut {
    Shortcut {
        keys,
        context,
        guard,
        effect,
        equivalent_command: None,
        exclusion_reason: Some(reason),
    }
}

const GLOBAL_STUDIO_GUARD: &str =
    "terminal sans focus, aucun champ texte focalisé dans UI v2 et écran Studio de montage affiché";
const TIMELINE_SHORTCUT_GUARD: &str =
    "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll";

const SHORTCUTS: &[Shortcut] = &[
    shortcut(
        "Ctrl+J",
        "global_shell",
        "terminal sans focus, hors saisie texte active, sélecteur de projet fermé et écran != Browser",
        "Affiche ou masque le panneau de travail partagé.",
        Some(
            "desktop command <request.json> (shell_preferences, panel_visible = inverse de state.shell_preferences.panel_visible)",
        ),
    ),
    excluded(
        "Enter",
        "project_selector",
        "recherche de projet focalisée, requête non vide et au moins un projet filtré",
        "Active le premier projet filtré.",
        "Active le premier résultat d’une recherche focalisée ; select_project exige un project_id exact et ne reproduit pas ce geste de saisie.",
    ),
    excluded(
        "Enter / Space",
        "browser_surface_picker",
        "sélecteur de surface Browser focalisé au clavier",
        "Ouvre ou ferme le sélecteur de surface Browser.",
        "Bascule un popover focalisé : état d’interface éphémère, sans contrat de commande.",
    ),
    excluded(
        "Escape",
        "browser_surface_picker",
        "sélecteur de surface Browser affiché",
        "Ferme le sélecteur et bloque sa réouverture au survol.",
        "Ferme un popover et modifie son état temporaire de survol : sans contrat de commande.",
    ),
    excluded(
        "Escape",
        "browser_navigator_dock",
        "dock Navigator ouvert",
        "Ferme le dock des sessions et onglets.",
        "Ferme un tiroir local : état d’interface éphémère, sans contrat de commande.",
    ),
    excluded(
        "Escape",
        "browser_tab_rail",
        "rail d’onglets Browser affiché",
        "Ferme le menu de session, le renommage et le menu d’ouverture de page.",
        "Ferme des menus et éditeurs transitoires du rail : sans contrat de commande.",
    ),
    excluded(
        "Escape",
        "shell_context_popover",
        "ancre de contexte active affichée",
        "Ferme le popover de contexte et bloque sa réouverture au survol.",
        "Ferme un popover et modifie son état temporaire de survol : sans contrat de commande.",
    ),
    // Studio-wide transport (`ui-v2 studio`).
    shortcut(
        "Space",
        "global_studio",
        GLOBAL_STUDIO_GUARD,
        "Lecture / pause de la composition active.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=toggle_play)"),
    ),
    shortcut(
        "ArrowLeft / ArrowRight",
        "global_studio",
        GLOBAL_STUDIO_GUARD,
        "Recule ou avance d’une image.",
        Some(
            "desktop command <request.json> (composition : studio_timeline_action, live_action=step_frames {frames=-1|1} ; VideoReview : studio_review_control, review=video, transport=step, step_frames=-1|1)",
        ),
    ),
    shortcut(
        "Shift+ArrowLeft / Shift+ArrowRight",
        "global_studio",
        GLOBAL_STUDIO_GUARD,
        "Recule ou avance d’une seconde.",
        Some(
            "desktop command <request.json> (composition : studio_timeline_action, live_action=step_seconds {seconds=-1|1} ; VideoReview : studio_review_control, review=video, transport=step, step_frames=-<fps>|<fps>)",
        ),
    ),
    shortcut(
        "Home / End",
        "global_studio",
        GLOBAL_STUDIO_GUARD,
        "Va au début ou à la fin de la lecture.",
        Some(
            "desktop command <request.json> (composition : studio_timeline_action, live_action=seek_start|seek_end ; VideoReview : studio_review_control, review=video, transport=first|last)",
        ),
    ),
    excluded(
        "C",
        "global_studio",
        GLOBAL_STUDIO_GUARD,
        "Ouvre le compositeur de commentaire de la vue courante.",
        "Ouvre un compositeur de commentaire et attend une saisie focalisée : aucun champ de texte n’est exposé par le contrat live.",
    ),
    shortcut(
        "Enter",
        "global_studio",
        "terminal sans focus, aucun champ texte focalisé dans UI v2 et un clip voix off candidat est sélectionné",
        "Valide le candidat voix off sélectionné.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=validate_voiceover_candidate)",
        ),
    ),
    shortcut(
        "Delete / Backspace",
        "global_studio",
        "terminal sans focus, aucun champ texte focalisé dans UI v2 et un clip voix off candidat est sélectionné",
        "Rejette (supprime) le candidat voix off sélectionné.",
        Some("editing-studio timeline edit <request.json> (action delete)"),
    ),
    // Montage / timeline (`handle_shortcuts` et menu contextuel des clips).
    shortcut(
        "Space",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Lecture / pause.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=toggle_play)"),
    ),
    shortcut(
        "Delete / Backspace",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Supprime les clips sélectionnés.",
        Some("editing-studio timeline edit <request.json> (action delete)"),
    ),
    shortcut(
        "Ctrl+Z",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, et sans Shift",
        "Annule la dernière édition.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=undo)"),
    ),
    shortcut(
        "Ctrl+Y ou Ctrl+Shift+Z",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Rétablit l’édition annulée.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=redo)"),
    ),
    shortcut(
        "Enter",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, et un candidat voix off est sélectionné",
        "Valide le candidat voix off.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=validate_voiceover_candidate)",
        ),
    ),
    shortcut(
        "I",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, sans Ctrl/Alt/Shift",
        "Pose le point d’entrée de la zone de travail au playhead.",
        Some(
            "desktop command <request.json> (studio_timeline, work_area={action:set_in, time_us:...})",
        ),
    ),
    shortcut(
        "O",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, sans Ctrl/Alt/Shift",
        "Pose le point de sortie de la zone de travail au playhead.",
        Some(
            "desktop command <request.json> (studio_timeline, work_area={action:set_out, time_us:...})",
        ),
    ),
    shortcut(
        "X",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, sans Ctrl/Alt/Shift",
        "Sélectionne la plage du clip actif comme zone de travail.",
        Some(
            "desktop command <request.json> (studio_timeline, work_area={action:mark_selected_clip})",
        ),
    ),
    shortcut(
        "Alt+X ou D",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, sans Ctrl (D sans Shift)",
        "Efface la zone de travail.",
        Some("desktop command <request.json> (studio_timeline, work_area={action:clear})"),
    ),
    shortcut(
        "Shift+I / Shift+O",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, sans Ctrl/Alt",
        "Déplace le playhead sur l’entrée ou la sortie de la zone de travail.",
        Some(
            "desktop command <request.json> (studio_timeline, playhead_us = work_area.in_us ou work_area.out_us lu dans state.timeline)",
        ),
    ),
    shortcut(
        "Ctrl+B",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Coupe tous les clips sélectionnés au playhead.",
        Some(
            "editing-studio timeline edit <request.json> (une action split par clip_id sélectionné ; tout clip Quiz atomique bloque l’opération)",
        ),
    ),
    shortcut(
        "Ctrl+C",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Copie les clips sélectionnés.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=copy_selected)"),
    ),
    shortcut(
        "Ctrl+Shift+C",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Copie les attributs de présentation du clip principal sélectionné.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=copy_attributes)"),
    ),
    shortcut(
        "Ctrl+X",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Coupe les clips sélectionnés.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=cut_selected)"),
    ),
    shortcut(
        "Ctrl+V",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Colle les clips au playhead.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=paste_at_playhead)",
        ),
    ),
    shortcut(
        "Ctrl+Shift+V",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Colle les attributs sur les clips compatibles.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=paste_attributes)",
        ),
    ),
    shortcut(
        "Ctrl+D",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Duplique les clips sélectionnés.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=duplicate_selected)",
        ),
    ),
    shortcut(
        "Ctrl+Shift+S",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Extrait l’audio intégré du clip vidéo sélectionné.",
        Some("editing-studio timeline edit <request.json> (action extract_video_audio)"),
    ),
    shortcut(
        "Ctrl+G",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Groupe les clips sélectionnés.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=group_selected)"),
    ),
    shortcut(
        "Ctrl+Shift+G",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Dégroupe les clips sélectionnés.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=ungroup_selected)",
        ),
    ),
    shortcut(
        "Alt+G",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Crée une séquence composée depuis la sélection.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=create_compound_sequence)",
        ),
    ),
    shortcut(
        "V",
        "montage_timeline",
        "timeline affichée, hors saisie texte active, hors partage de timeline et hors assemblage vidéo A/B ou B-roll, sans Ctrl/Alt/Shift",
        "Active ou désactive les clips sélectionnés.",
        Some("editing-studio timeline edit <request.json> (action set_clips_enabled)"),
    ),
    excluded(
        "Escape",
        "montage_timeline",
        TIMELINE_SHORTCUT_GUARD,
        "Annule le glisser-déposer de timeline ou la plage de sélection en cours.",
        "Annule un geste de souris en cours : état éphémère de l’interface, sans contrat de commande.",
    ),
    shortcut(
        "Enter",
        "chronology_rename",
        "champ de renommage focalisé, perte de focus et nom de 1 à 80 caractères",
        "Valide le nouveau nom de la chronologie.",
        Some(
            "editing-studio timeline rename <request.json> (project_id, composition_id, expected_revision, name)",
        ),
    ),
    shortcut(
        "Enter",
        "track_rename",
        "champ de renommage focalisé, perte de focus et nom de 1 à 80 caractères",
        "Valide le nouveau nom de la piste ou du calque.",
        Some(
            "editing-studio timeline edit <request.json> (action rename_track, track_id, name, project_id, composition_id, expected_revision)",
        ),
    ),
    // Atelier Texte & audio : historique et sélection propres au document de texte.
    shortcut(
        "Ctrl+Z",
        "text_audio",
        "hors saisie texte active et sans Shift",
        "Annule la dernière édition de la composition.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=undo)"),
    ),
    shortcut(
        "Ctrl+Y ou Ctrl+Shift+Z",
        "text_audio",
        "hors saisie texte active",
        "Rétablit l’édition annulée de la composition.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=redo)"),
    ),
    excluded(
        "S",
        "text_audio",
        "hors saisie texte active, sans Ctrl/Alt",
        "Coupe le passage sélectionné.",
        "Coupe un passage dans le document Texte & audio ; aucun contrat CLI ne pilote la sélection de passages.",
    ),
    excluded(
        "Delete / Backspace",
        "text_audio",
        "hors saisie texte active",
        "Supprime le passage sélectionné, sinon le clip de timeline sélectionné.",
        "Supprime le passage sélectionné dans le document Texte & audio ; la suppression de clips passe par studio_timeline_action.delete_selected.",
    ),
    // Audio workbench.
    shortcut(
        "Ctrl+Z",
        "audio_workbench",
        "hors saisie texte active et sans Shift",
        "Annule la dernière édition.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=undo)"),
    ),
    shortcut(
        "Ctrl+Y ou Ctrl+Shift+Z",
        "audio_workbench",
        "hors saisie texte active",
        "Rétablit l’édition annulée.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=redo)"),
    ),
    shortcut(
        "Space",
        "audio_workbench",
        "hors saisie texte active et un clip voix off candidat est sélectionné (sinon transport global_studio)",
        "Lecture / pause.",
        Some("desktop command <request.json> (studio_timeline_action, live_action=toggle_play)"),
    ),
    shortcut(
        "Enter",
        "audio_workbench",
        "hors saisie texte active et un clip voix off candidat est sélectionné",
        "Valide le candidat voix off.",
        Some(
            "desktop command <request.json> (studio_timeline_action, live_action=validate_voiceover_candidate)",
        ),
    ),
    shortcut(
        "Delete / Backspace",
        "audio_workbench",
        "hors saisie texte active et un clip voix off candidat est sélectionné",
        "Rejette (supprime) le candidat voix off.",
        Some("editing-studio timeline edit <request.json> (action delete)"),
    ),
    // Assemblage B-roll (`editing_studio_broll_ui.rs`).
    excluded(
        "Enter",
        "broll_assembly",
        "hors saisie texte active, aperçu prêt et édition autorisée",
        "Applique le plan d’assemblage B-roll prévisualisé.",
        "Applique un brouillon d’aperçu local ; l’équivalent métier est studio_assemble_broll, qui exige sa propre prévisualisation.",
    ),
    excluded(
        "Escape",
        "broll_assembly",
        "hors saisie texte active",
        "Réinitialise le brouillon et l’aperçu B-roll.",
        "Réinitialise un brouillon d’aperçu local : état éphémère sans contrat de commande.",
    ),
    // Visuels de script.
    excluded(
        "Ctrl+S",
        "script_visuals",
        "document sale, hors import de candidats, transfert, sélecteur de fichier, transfert groupé ou téléchargement de galerie, aucune sauvegarde en cours, pas de transfert préparé ni de révision externe en attente",
        "Enregistre le document de visuels.",
        "Enregistre le document Visuels du script depuis l’interface ; l’agent importe ses recommandations par un script dédié, la sauvegarde reste GUI.",
    ),
    // Revue du design.
    excluded(
        "Escape",
        "design_review",
        "le panneau de design est ouvert",
        "Ferme le panneau de design.",
        "Ferme un modal de planche : état d’interface éphémère, sans contrat de commande.",
    ),
    excluded(
        "Ctrl+Enter",
        "design_review",
        "le compositeur de commentaire d’image a le focus et la sauvegarde est valide (ancre de brouillon, texte non vide, aucune preuve ou sauvegarde en cours, brouillon synchronisé, aucun verrou de mutation de rendu)",
        "Enregistre le commentaire d’image en cours.",
        "Enregistre un commentaire depuis un compositeur focalisé ; le contrat live n’expose pas ce champ de saisie.",
    ),
    // Revue vidéo : le handler est global ; la CLI exige une version sélectionnée.
    shortcut(
        "Space",
        "video_review",
        GLOBAL_STUDIO_GUARD,
        "Lecture / pause de l’aperçu vidéo actif.",
        Some(
            "desktop command <request.json> (studio_review_control, review=video, transport=play_pause ; version vidéo sélectionnée requise)",
        ),
    ),
    shortcut(
        "ArrowLeft",
        "video_review",
        GLOBAL_STUDIO_GUARD,
        "Recule d’une image dans la version vidéo.",
        Some(
            "desktop command <request.json> (studio_review_control, review=video, transport=step, step_frames=-1 ; version et index d’images requis)",
        ),
    ),
    shortcut(
        "ArrowRight",
        "video_review",
        GLOBAL_STUDIO_GUARD,
        "Avance d’une image dans la version vidéo.",
        Some(
            "desktop command <request.json> (studio_review_control, review=video, transport=step, step_frames=1 ; version et index d’images requis)",
        ),
    ),
    shortcut(
        "Home",
        "video_review",
        GLOBAL_STUDIO_GUARD,
        "Va à la première image de la version vidéo.",
        Some(
            "desktop command <request.json> (studio_review_control, review=video, transport=first ; version et index d’images requis)",
        ),
    ),
    shortcut(
        "End",
        "video_review",
        GLOBAL_STUDIO_GUARD,
        "Va à la dernière image de la version vidéo.",
        Some(
            "desktop command <request.json> (studio_review_control, review=video, transport=last ; version et index d’images requis)",
        ),
    ),
    excluded(
        "Ctrl+Enter",
        "video_review",
        "le compositeur de commentaire média a le focus et la sauvegarde est valide (ancre de brouillon, texte non vide, aucune preuve ou sauvegarde en cours, brouillon synchronisé, aucun verrou de mutation de rendu)",
        "Enregistre le commentaire média en cours.",
        "Enregistre un commentaire depuis un compositeur focalisé ; le contrat live n’expose pas ce champ de saisie.",
    ),
    // Dossier & Prompts.
    excluded(
        "Ctrl+S",
        "dossier",
        "le document users.md est actif",
        "Enregistre le document utilisateur du dossier.",
        "La sauvegarde de users.md garde sa détection de conflit et reste une action GUI ; work_panel_control lit et sélectionne sans écrire.",
    ),
    // Fenêtres modales, menus contextuels et séparateurs (`shell_ui`, `skills_ui`, `tts_generation`, `workspace_screens_ui`, `panel_resize`).
    excluded(
        "Escape",
        "studio_modals",
        "modale guide skill, générateur vocal ou création de projet non bloquée ouverte, ou menu contextuel ouvert",
        "Ferme la modale ou le menu contextuel actif.",
        "Ferme un modal ou un menu contextuel : état d’interface éphémère, sans contrat de commande.",
    ),
    shortcut(
        "Escape",
        "audio_tts_modal",
        "le générateur vocal est ouvert, sans popup ni autre modale au-dessus (Edge TTS ou Google Gemini)",
        "Ferme le générateur vocal et son aperçu.",
        Some(
            "desktop command <request.json> (studio_audio_tts, operation={action:close})",
        ),
    ),
    excluded(
        "ArrowUp / ArrowDown",
        "panel_resize",
        "le séparateur de panneau horizontal a le focus",
        "Ajuste la hauteur du panneau de 8 points.",
        "Ajuste la hauteur du panneau au clavier ; les dimensions du panneau ne sont pas exposées par une commande.",
    ),
    excluded(
        "ArrowLeft / ArrowRight",
        "browser_tab_rail_resize",
        "le séparateur du rail d’onglets a le focus, dock large et surface autre que Navigator",
        "Réduit ou augmente la largeur du rail de 12 points.",
        "Ajuste une dimension locale du rail ; aucune commande live n’expose cette largeur.",
    ),
];

pub(crate) fn print() -> Result<(), String> {
    let shortcuts = SHORTCUTS
        .iter()
        .map(|shortcut| {
            json!({
                "keys": shortcut.keys,
                "context": shortcut.context,
                "guard": shortcut.guard,
                "effect": shortcut.effect,
                "equivalent_command": shortcut.equivalent_command.map(Value::from),
                "exclusion_reason": shortcut.exclusion_reason.map(Value::from),
            })
        })
        .collect::<Vec<_>>();
    print_json(&json!({
        "schema_version": 1,
        "shortcuts": shortcuts,
    }))
}

#[cfg(test)]
mod c3_tests {
    #[test]
    fn no_egui_wording_in_shortcuts_or_tool_catalog() {
        let src = include_str!("shortcuts.rs");
        let active = &src[..src.find("mod c3_tests").unwrap_or(src.len())];
        assert!(!active.contains("egui"), "egui found in shortcuts");
        assert!(!active.contains("wants_keyboard_input"), "wants_keyboard_input found in shortcuts");
        assert!(!active.contains("src/app/"), "src/app/ found in shortcuts");

        let tc = include_str!("../tool_catalog.rs");
        let tc_active = &tc[..tc.find("#[cfg(test)]").unwrap_or(tc.len())];
        assert!(!tc_active.contains("egui"), "egui found in tool_catalog");
        assert!(!tc_active.contains("wants_keyboard_input"), "wants_keyboard_input found in tool_catalog");
        assert!(!tc_active.contains("src/app/"), "src/app/ found in tool_catalog");
    }
}

#[cfg(test)]
mod tests {
    use super::SHORTCUTS;
    use std::collections::HashSet;

    #[test]
    fn shortcuts_catalog_entries_are_well_formed_and_unique_per_context() {
        let mut seen = HashSet::new();
        for entry in SHORTCUTS {
            assert!(!entry.keys.trim().is_empty());
            assert!(!entry.context.trim().is_empty());
            assert!(!entry.guard.trim().is_empty());
            assert!(!entry.effect.trim().is_empty());
            assert!(
                seen.insert((entry.context, entry.keys)),
                "duplicate shortcut ({}, {})",
                entry.context,
                entry.keys
            );
            if let Some(command) = entry.equivalent_command {
                // Live timeline actions only exist as `desktop command` requests.
                assert!(
                    command.starts_with("editing-studio ")
                        || command.starts_with("desktop command "),
                    "unexpected command format: {command}"
                );
            }
        }
    }

    #[test]
    fn every_shortcut_declares_either_a_command_or_an_explicit_exclusion() {
        for entry in SHORTCUTS {
            assert_ne!(
                entry.equivalent_command.is_some(),
                entry.exclusion_reason.is_some(),
                "({}, {}) must declare exactly one of equivalent_command/exclusion_reason",
                entry.context,
                entry.keys
            );
        }
        // The audited exclusions are GUI-only: global preview transport,
        // transient modal or gesture state, a focused text composer, or a save
        // with its own conflict check.
        for (context, keys) in [
            ("project_selector", "Enter"),
            ("browser_surface_picker", "Enter / Space"),
            ("browser_surface_picker", "Escape"),
            ("browser_navigator_dock", "Escape"),
            ("browser_tab_rail", "Escape"),
            ("shell_context_popover", "Escape"),
            ("browser_tab_rail_resize", "ArrowLeft / ArrowRight"),
            ("global_studio", "C"),
            ("montage_timeline", "Escape"),
            ("text_audio", "S"),
            ("text_audio", "Delete / Backspace"),
            ("broll_assembly", "Enter"),
            ("broll_assembly", "Escape"),
            ("script_visuals", "Ctrl+S"),
            ("design_review", "Escape"),
            ("design_review", "Ctrl+Enter"),
            ("video_review", "Ctrl+Enter"),
            ("dossier", "Ctrl+S"),
            ("studio_modals", "Escape"),
            ("panel_resize", "ArrowUp / ArrowDown"),
        ] {
            let entry = SHORTCUTS
                .iter()
                .find(|entry| entry.context == context && entry.keys == keys)
                .unwrap_or_else(|| panic!("missing shortcut ({context}, {keys})"));
            assert!(
                entry.equivalent_command.is_none() && entry.exclusion_reason.is_some(),
                "({context}, {keys}) must stay an explicit exclusion"
            );
        }
        for (context, keys) in [
            ("global_shell", "Ctrl+J"),
            ("chronology_rename", "Enter"),
            ("track_rename", "Enter"),
            ("text_audio", "Ctrl+Z"),
            ("text_audio", "Ctrl+Y ou Ctrl+Shift+Z"),
            ("montage_timeline", "Shift+I / Shift+O"),
            ("global_studio", "ArrowLeft / ArrowRight"),
            ("global_studio", "Shift+ArrowLeft / Shift+ArrowRight"),
            ("global_studio", "Home / End"),
        ] {
            let entry = SHORTCUTS
                .iter()
                .find(|entry| entry.context == context && entry.keys == keys)
                .unwrap_or_else(|| panic!("missing shortcut ({context}, {keys})"));
            assert!(
                entry.equivalent_command.is_some() && entry.exclusion_reason.is_none(),
                "({context}, {keys}) must expose a CLI equivalent"
            );
        }
    }
}
