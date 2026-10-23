# Voix · Nettoyage et narration — 20 octobre 2026

Maquette ciblée du module natif **Nettoyage voix off**, état d’une narration complète Vivienne à valider, prise importée absente et formulaire d’audition vide.

## Livrables

- [Maquette PNG](proposal-voice-workbench.png) — 1920 × 1032.
- [Source SVG modifiable](proposal-voice-workbench.svg).
- [Spécification des contrôles, preuves et mouvements](implementation-spec.md).
- [Capture utilisateur](baseline-user.png) et [capture framebuffer du build ouvert](baseline-live-egui.png).
- [Exploration ImageGen conservée, non fidèle aux contrôles](explorations/imagegen-concept-v1.png) · [prompt exact](explorations/imagegen-prompt.md).

La capture live a été prise dans le build debug actuellement ouvert, sur `module:voice` et le même `projectId` que la capture jointe. Elle inclut `Lecture des demandes partagées…`; la capture utilisateur montre la même demande en attente après chargement. Le titre est coupé dans le framebuffer live par sa position de défilement. La comparaison détaillée figure dans la spécification.

## Implémentation

Le code place maintenant le titre et le contexte Desktop sur une rangée à partir de 1 280 points de largeur, garde le centre de validation sur toute la largeur, puis place la colonne de travail voix à gauche et l’éditeur TTS à droite. Sous 1 280 points, les colonnes s’empilent. Le sélecteur d’étape TTS a un filet d’accent animé de 160 ms; les changements de contenu et les gardes restent immédiats.

L’éditeur TTS vit dans [`voice_tts_editor_ui.rs`](../../../native/track-content-desktop/src/app/voice_tts_editor_ui.rs); le routage et la mise en page restent dans `voice_ui.rs`. Le worktree courant contient également la carte de création des deux profils de timbre et le nettoyage seul sous **outil avancé**, décrits dans [la fiche voix-profils](../voice-profiles-2026-10-20/README.md). Ce panneau est plus récent que la capture d’origine et n’est pas représenté dans la maquette de cette fiche.

Le build diagnostique officiel du 20 octobre n’a pas abouti : Cargo a remonté 32 erreurs dans d’autres modules du worktree, notamment `app_state.rs`, `capcut_ui.rs`, `capture_ui.rs`, `media_ui.rs`, `run_state.rs` et `speech_ui.rs`. La compilation fraîche ne signale aucun diagnostic dans `voice_ui.rs` ni `voice_tts_editor_ui.rs`, mais aucun bundle n’a été publié. Il n’y a donc pas de capture post-build; `agent-control status` renvoie `running: false`, et l’exécutable debug existant conserve son empreinte baseline. Aucun test automatisé ni aucune action audio n’a été lancé.
