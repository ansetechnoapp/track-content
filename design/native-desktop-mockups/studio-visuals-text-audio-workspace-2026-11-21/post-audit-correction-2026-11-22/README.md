# Visuels et Texte & audio — audit correctif — 22 novembre 2026

## Défauts corrigés

- Le watcher de Visuels détectait l’identité externe, mais un document occupé pouvait rester en attente d’un rechargement manuel. Il recharge maintenant automatiquement quand le document est propre et l’éditeur inactif. Si le brouillon est sale, il reste conservé, l’autosauvegarde est suspendue et la résolution explicite propose de copier le brouillon avant de recharger.
- Le calcul de hauteur de l’aperçu pouvait donner à f32::clamp une borne maximale inférieure à la borne minimale lorsque la fenêtre était basse. Le calcul borne désormais les deux côtés et le test preview_height_clamp_is_valid_for_short_panels vérifie les tailles courtes.
- Le déplacement d’Annuler/Rétablir rendait la toolbar compacte Texte & audio trop dense : zoom et curseur se chevauchaient avec le contexte sélectionné. Sous 1 120 points de largeur locale, zoom et curseur passent sur une seconde rangée; le contexte de clip est limité à 18 caractères.

Les tests ajoutés pour les deux états du watcher et la hauteur d’aperçu sont external_revision_waits_for_edits_and_reloadable_state, dirty_state_keeps_conflict_visible_and_cancels_autosave et preview_height_clamp_is_valid_for_short_panels.

## Captures post-audit

Ces captures viennent du bundle gui-diagnostics side-by-side f5f7a55f9c9d9a9dad3fb7fa5c22bfddc17d403ad270495b7a2e25b1a21f454e. Le SHA-256 de l’exécutable est 73c240ca79fbb21f791850707c623bfa0b0e83eceb09c7ebfbd1958132c57437; le bundle n’a pas été activé. Les quatre manifestes signalent visualInspectionComplete=true et fixtureRevisionUnchanged=true. Les PNG ont été hashés puis inspectés visuellement.

- Visuels, 1280 × 820 : [PNG](visuals-1280x820/editing-studio-script-visuals.png), SHA-256 57350f6e70fc70743a34fc4daec8aaa738e6f40c74c2b66499d8c29810856835.
- Visuels, 980 × 680 : [PNG](visuals-980x680/editing-studio-script-visuals-compact.png), SHA-256 bd32c0de1065e05481a7093eb08a6dc50aceb26cfd56ead307f831a79241e741.
- Texte & audio, 1280 × 820 : [PNG](text-audio-1280x820/editing-studio-text-audio.png), SHA-256 1eb1242e5935233adc9988da6baba4fb8846f5b5e4b8c7585fffb0f9317694b0.
- Texte & audio, 980 × 680 : [PNG](text-audio-980x680/editing-studio-text-audio-compact.png), SHA-256 9c00a1295978e98b8379784912297647c6dd6a3fe6e0b8edb9af8bfa83c5702b.

Revue visuelle : Visuels ne montre plus le bandeau supérieur; la galerie reste confinée à gauche et Aperçu/Détails restent à droite. Le viewport compact révèle la suite de l’inspecteur par défilement. Texte & audio n’a plus la rangée grise vide; Annuler et Rétablir suivent TIMELINE. En compact, zoom et curseur sont visiblement séparés sur une deuxième rangée, sans recouvrement.

## Validation

- cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop : succès.
- cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2 : 1 343 réussis, 0 échec, 4 ignorés.
- packaging/Build-AgentUpdate.mjs --diagnostics : succès, 59 avertissements, aucune erreur. Bundle non activé.
- rustfmt --check ciblé sur editing_studio_text_audio_ui.rs et editing_studio_script_visuals_ui/gallery.rs : succès.
- git diff --check sur les fichiers de code ciblés : succès.
- rustfmt --check du fichier principal Visuels : écarts de format dans l’ordre des imports/modules et le scan des médias, hors des corrections de cet audit; laissés intacts.

## Limites

Les fixtures sont synthétiques et temporaires; aucun script, média ou montage du projet utilisateur n’a été chargé ou modifié. La fixture Visuels contient un seul candidat et indique Aucun montage; elle confirme la géométrie de la colonne et le confinement d’une carte, pas le comportement d’une grille à plusieurs cartes ni l’affichage d’une timeline active. Les boutons, Ctrl+S, undo et redo n’ont pas été cliqués; actionParityTested et releasePackageTested restent false. Aucune navigation n’a été envoyée à la fenêtre utilisateur.
