# Studio : lecteur noir et icônes de timeline

## Causes observées

- La capture utilisateur `20261028-0245-06.0404794.mp4` montre le montage Mirinda et un aperçu noir. Dans la WebView2 ouverte, le manifeste est chargé, le renderer existe, mais aucun élément vidéo n’est créé.
- `player.html` utilise encore `rendering` dans `syncComposition` et `tick`, alors que cette variable a été retirée. La sonde live confirme `typeof rendering === 'undefined'`. La première référence provoque une exception; la boucle de lecture cesse aussi de programmer ses frames.
- Le helper des icônes dans `app/editing_studio_rush_ui.rs` lit la réponse du scope `push_id`, au lieu de la réponse du bouton retournée dans `inner`. La correction concerne les commandes partageant ce helper, dont la poubelle.
- Après la première relance, la page corrigée présente `generation=0` et `composition=null` malgré une composition native active. Les scripts peuvent être envoyés au document initial de WebView2 puis perdus à sa navigation. Le lecteur attend désormais `PageLoadEvent::Finished` sur son URL exacte avant d’appliquer et mémoriser la source.

## Corrections et prévention

- Retrait des deux gardes `rendering` obsolètes.
- Attente native du chargement du document du lecteur; réinitialisation de ce signal si la WebView doit être recréée.
- Réponse `push_id(...).inner` pour les boutons de timeline.
- Test Node exécutant le script inline réel (aperçu, lecture, tick, pause, seek); fixture egui simulant un clic puis suppression et annulation.
- Deux corrections de compilation minimales dans les modifications concurrentes de `shell_ui.rs` : bloc autour de l’expression conditionnelle `cfg` et annotation de l’`Option<ProjectRegistryProjection>` devenue indéductible sous Windows. Les autres modifications concurrentes sont conservées.

## Vérification

- 13 tests Node réussis (lecteur et helpers de contexte/reçu).
- Essai live du premier correctif : curseur 10,066667 → 10,721457 s, pause confirmée; 1 183 046 composantes de couleur dépassent 30 dans le framebuffer WebGL. Capture `work/studio-playback-fix/preview-restored.png`.
- Premier bundle `84b500d54e31aba9412ee8d90b3661adef95dd985d5ff62c334c9b0492313070` publié et raccourci activé; il ne comprend pas encore l’attente de chargement ajoutée après sa qualification.
- Les essais de clic injectés ne prouvent pas encore la suppression. Le montage relu par CLI reste à la révision 61, avec deux clips vidéo et deux textes; aucune suppression durable laissée.
- Audit du registre : 13 identités côté dossier, index, Desktop et D1. Parité globale non vérifiée, inventaire CapCut incompatible; aucune mutation d’identité effectuée.
- Fixture Rust réussie : `app::editing_studio_rush_ui::tests::delete_timeline_icon_click_removes_and_undo_restores_selected_clip`, 1 réussi, 545 filtrés. Bail 3 072 Mio / 1 thread; réserve système ajustée localement à 6 144 Mio pour cette seule validation, selon le mécanisme prévu au fichier 02. Le défaut de clic est couvert par pression/relâchement egui, suppression et restauration Undo.
- Bundle `e15f6ec2de198c69a972e381e9a46b055563913faada58b2c8de93c0a41e287e` reconstruit en parallèle et démarré après la correction de chargement : le manifeste est chargé et la vidéo atteint `readyState=4` dès la relance, sans injection de secours. Essai lecture 0 → 0,580615 s, pause confirmée, 1 195 075 composantes non sombres. Reçus `work/studio-playback-fix/final-player.json` et `final-play-check.json`.
- Les modifications concurrentes du panneau de projet affectent la disposition pendant les essais; elles ne sont pas une preuve de fonctionnement ou d’échec de la suppression. La dernière vérification de cette commande repose sur la fixture egui réussie. Le raccourci a été activé explicitement avec `Activate-DesktopShortcut.ps1` vers la publication vérifiée `e15f6ec2…`; une publication normale ultérieure est également en cours dans l’autre tâche. La compilation diagnostique redondante en attente a été annulée avant acquisition du verrou.
- État final contrôlé : session PID 20700, Studio Mirinda ouvert, montage révision 61 non modifié et non en sauvegarde, curseur en pause à 0,580615 s.
