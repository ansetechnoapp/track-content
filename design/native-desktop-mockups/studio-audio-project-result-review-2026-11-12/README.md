# Studio Audio — réception et validation des rendus du projet

Date : 12 novembre 2026  
Statut : parcours implémenté dans les sources le 12 novembre 2026. `cargo check --locked --offline --jobs 2` et les tests ciblés Node/Rust passent. La revue interactive post-build reste à faire; la fenêtre ouverte n’a pas été redémarrée.

## Parcours demandé

Depuis **Audio → Sources**, retrouver un rendu terminé du projet courant, le préécouter, le valider après écoute complète, puis choisir explicitement **Insérer dans la timeline**. Fermer la fenêtre sans validation laisse le rendu en attente. Un résultat ne peut être repris que pour son projet, son montage, son texte et son MP3 exacts.

## Référence et comparaison au code

- `baseline/audio-sources-live.png` est une capture de la fenêtre native courante, à 1280 × 820 pixels et points, `pixels_per_point = 1`, avec le montage non modifié. Elle montre **Audio → Sources**, **+ Générer une voix**, les panneaux Audio et la timeline vide.
- `baseline/tts-generation-live.png` montre la fenêtre Edge TTS courante, avec les onglets **Edge TTS / Google Gemini**, le formulaire mono-voix, la préécoute et **Insérer dans la timeline**.
- Le code correspondant se trouve dans `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs`, `project_results.rs`, `tts_generation.rs`, `native/track-content-desktop/src/editing_studio/audio_results.rs` et `native/track-content-desktop/src/app/editing_studio_ui.rs`. Il charge les reçus locaux, propose le Duo, exige l’écoute complète, enregistre une décision liée au montage et garde l’insertion séparée.
- La capture live a été obtenue par `agent-control.mjs snapshot`; elle prouve le rendu et l’état visible, pas les interactions de cette proposition.

## Proposition déterministe

- `proposal-audio-sources.png` conserve le cadre natif et ajoute à **Sources** une section **Rendus à écouter et valider**, une action **Actualiser** et une carte pour le master réel du dossier `project/00000016`. La carte reprend la durée mesurée de 15 min 43 s, les deux voix et les 52 répliques du rapport de production. Le statut de repères mot à mot incomplets est visible. Le code ajoute maintenant cette file à partir de reçus projet vérifiés.
- `proposal-review-modal.png` remplace le formulaire de génération par un écran de revue du même résultat. La validation reste inactivée avant l’écoute complète. L’insertion reste distincte et inactivée jusqu’à la validation.
- `proposal-duo-generation.png` présente un mode Duo dans Edge TTS, le choix d’un manifeste de production et les rôles lus depuis ce manifeste. Le résultat retourne ensuite à la liste locale de Sources pour écoute et validation.
- Les propositions utilisent les dimensions et les couleurs lues dans les captures et dans `editing_studio_theme.rs`; elles ne prétendent pas montrer une build qui existe déjà.

![Proposition de la file de résultats dans Audio → Sources](proposal-audio-sources.png)

![Proposition de la fenêtre d’écoute et de validation](proposal-review-modal.png)

![Proposition du mode Duo intégré à Edge TTS](proposal-duo-generation.png)

## Comportement implémenté et mapping

| Élément | Comportement visé |
|---|---|
| **Rendus à écouter et valider** | Liste limitée au `projectId` actif, fondée sur des reçus locaux versionnés et les empreintes audio. Aucun endpoint d’Outils ni registre d’artefacts partagé. |
| **Actualiser** | Recherche les reçus du projet en arrière-plan et vérifie les chemins, l’identité et le SHA-256 audio avant de montrer un rendu. Une erreur laisse le message près de la liste. |
| Carte du rendu | Montre titre, durée, moteur, voix, état des sous-titres et statut de revue. Le détail long se replie en fenêtre compacte sans perdre l’accès à **Écouter et valider**. |
| **Écouter et valider** | Ouvre une fenêtre dédiée de revue du rendu. Le lecteur rejoue l’audio exact; le bouton de validation ne s’active qu’à la fin de la lecture. |
| **Valider la narration** | Écrit une décision locale atomique rattachée au projet, à la composition et au SHA-256 de l’audio. Fermer la fenêtre ne valide rien. |
| **Insérer dans la timeline** | Vérifie à nouveau projet, composition, reçu, fichier, SHA-256, approbation, piste Voix déverrouillée et absence de doublon; importe un seul clip Voiceover à la position de lecture. Aucune insertion automatique. |

L’état compact est prévu pour réorganiser les métadonnées sur deux lignes et garder les boutons accessibles dans le défilement local de **Sources**. Le corps de revue garde son défilement; ses actions restent visibles en pied. Aucun changement de hauteur minimale, de composition ou de lecture audio n’est proposé.

## Revue de conception

- **Tâche :** le contexte du projet reste dans l’en-tête global; la liste fait apparaître le résultat en attente et son action suivante.
- **Hiérarchie :** **Écouter et valider** est l’action principale de la carte; **Actualiser** reste secondaire. Dans la fenêtre, écouter précède la validation, puis l’insertion.
- **Lisibilité :** durée et voix sont immédiatement visibles. Le statut de synchronisation avertit que le SRT mot à mot n’est pas fiable.
- **État et récupération :** la liste affiche le chargement, l’erreur et les rendus vérifiés. La fenêtre bloque la validation jusqu’à la fin d’écoute et garde l’action d’insertion inactive tant que la décision exacte manque.
- **Limite :** les PNG restent des maquettes, pas des captures post-build. Ils ne prouvent pas le clavier, le focus, le défilement, la fin de lecture ni le comportement des boutons; ces points exigent une revue post-build et une interaction dans la fenêtre.

## Sources

- Capture live issue de la session Desktop `96957d57-b1bf-469a-8920-93d85aa5160d`; capture de la fenêtre TTS effectuée avant la navigation de comparaison.
- Code courant : `native/track-content-desktop/src/app/editing_studio_audio_ui/{sources.rs,tts_generation.rs}` et `native/track-content-desktop/src/app/editing_studio_ui.rs`.
- Rapport du master réel : `project/00000016/production/audio/narration-v2-duo/a15ab85f-105d-42f1-a19a-93df58df7f4b/narration-v2-duo-report.json`.

