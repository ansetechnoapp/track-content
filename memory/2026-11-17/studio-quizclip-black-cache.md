# Audit — lecture noire du QuizClip dans le Studio

## Périmètre

La demande directe porte sur l’écran noir du template Quiz, les logs, la correction et la prévention. Le document joint contient aussi des tâches plus larges sur le catalogue et les ratios; elles ne sont pas incluses dans cet audit ciblé.

Projet vérifié le 17 novembre 2026 : `projet-93c33ff9-7199-4c6b-9bac-4342b2502069`, composition `de77dfcf-61b8-49c2-9d62-4d0d590c64fd`, révision 216. Le problème se reproduisait à 03:54.

## Diagnostic confirmé par les logs

- Le cache précédent (`2accd142…`) avait été marqué `completed` et était décodable, mais ne pesait que 35 307 octets; la frame extraite à 5 s était noire. La validation vérifiait l’intégrité du fichier, pas son contenu visuel.
- Après correction du manifeste, l’infobulle du Desktop a révélé `Cache motion indisponible : sx is not defined`. `updateQuizzes()` lisait aussi `bottomCardY` hors de sa portée.
- Le clip Quiz ne transmettait pas son `track_index` dans le manifeste du navigateur. Il héritait donc de la piste 0, masquée dans ce montage, au lieu de la piste template visible.
- La sonde du média vidéo source a reçu `206 Partial Content` pour la plage demandée : le média était accessible. Cela écarte l’hypothèse d’un fichier source illisible comme cause de cette panne.

## Corrections

- `tools/studio-composition-render-browser.mjs` transmet désormais l’index de la vraie piste, les durées des clips Quiz et l’URL d’indice vérifiée. Le normaliseur reçoit ainsi la visibilité correcte.
- Le layout conserve les coordonnées nécessaires dans le runtime Quiz; `drawQuizAnswerGlow()` ne dépend plus de variables locales à `buildQuizRuntime()`.
- La validation du cache échantillonne maintenant une frame au milieu de la plage active de chaque QuizClip visible. FFmpeg mesure `YAVG` et `YMAX` pendant la passe de décodage complet. Si une mesure manque ou si `YAVG <= 30` et `YMAX <= 40`, le rendu échoue et le cache ne peut pas être marqué terminé.
- Les mesures sont conservées dans `quizVisualChecks` du rapport de rendu. Le hash des sources de rendu change aussi la clé du cache, ce qui a forcé la génération d’un nouveau cache après correction.
- La normalisation des chemins Windows a été renforcée dans le runner; les logs `206` confirment toutefois que ce n’était pas la cause du noir observé.

## Preuves du rendu final

- Le cache final est `78f9c4468692a80bf9c56907e05f6cc0834cb0e2b88d3fbc8f229a8b58632151`; son rapport porte `status: completed`.
- Artefacts du rendu : [rapport JSON](</C:/Users/kevin/.track-content/TrackContent/Desktop/editing-studio/projet-93c33ff9-7199-4c6b-9bac-4342b2502069/compositions/de77dfcf-61b8-49c2-9d62-4d0d590c64fd/.cache/motion/78f9c4468692a80bf9c56907e05f6cc0834cb0e2b88d3fbc8f229a8b58632151.report.json>) et [cache MP4](</C:/Users/kevin/.track-content/TrackContent/Desktop/editing-studio/projet-93c33ff9-7199-4c6b-9bac-4342b2502069/compositions/de77dfcf-61b8-49c2-9d62-4d0d590c64fd/.cache/motion/78f9c4468692a80bf9c56907e05f6cc0834cb0e2b88d3fbc8f229a8b58632151.mp4>).
- Le rapport confirme une vidéo H.264 de 1920 × 1080, 60 i/s, 541 images sur 9,016667 s, 2 448 233 octets. SHA-256 MP4 : `55b911f2c89ede93e882eb82ea2b5c01a6e8dbd167c9878e3c8a2b2704b91b0c`.
- La garde anti-noir a effectivement contrôlé la frame 270 du Quiz (`timeUs=234266667`, soit 4,5 s dans la plage rendue) : `YAVG=38.056`, `YMAX=233`; elle est acceptée. Une frame noire ou un canevas de secours sombre aurait échoué au seuil.
- La frame extraite à 5 s montre le quiz complet. Dans le Desktop, l’aperçu à 03:54 montre le Quiz au centre du canevas 16:9, sans message d’erreur; la session est restée à la révision 216, `dirty=false`.

### Frame extraite du cache, à 5 s

[quizclip-cache-5s.png](quizclip-cache-5s.png) — SHA-256 `A4027200F35B6753DDA06A5C5B60D65A7AB9E16A3B74F1A0B16E12AAA1B615BB`.

### Capture du Studio, tête de lecture à 03:54

[quizclip-studio-3m54s.png](quizclip-studio-3m54s.png) — SHA-256 `57625101477E75BAE74A562E27E5CA5783BA1D68247C92BAFA5166E93DB2821B`.

## Vérifications automatisées

- `node --test tools/studio-composition-render.test.mjs` : 41/41 réussis dans `track_content`, 40/40 dans `track_content-quiz-template`. Ces tests couvrent notamment l’échantillonnage des QuizClip visibles, le rejet des frames presque noires et le mapping de piste.
- `node --test native/track-content-desktop/tests/composition-renderer-text-spacing.test.mjs` : 4/4 réussis dans chacun des deux worktrees, dont le test de dessin du halo Quiz.
- `git diff --check` est vérifié en fin de correction pour les fichiers ciblés.

## Limite

Aucun fichier Rust n’a été modifié. Le rendu réel a été vérifié avec le binaire Desktop debug déjà installé; le build Rust complet n’a donc pas été relancé.

## Complément — aperçu natif direct (17 novembre 2026)

L’audit du plan d’interface a confirmé que l’insertion crée déjà un seul `QuizClip`, que son Inspecteur est relié à la sélection et que l’éclatement en calques est une action explicite. Le code ne montrait donc pas de décomposition automatique ni d’annulation du cache lors d’un simple seek; le cache était relancé après changement de signature de composition. Les assertions plus larges du plan sur ces deux comportements ne correspondent pas au trajet présent.

`native_playback/engine/quiz_painter.rs` dessine désormais le quiz dans le lecteur egui sans MP4 quand il est seul, avec les ratios Contain/Cover, la révélation, les choix et les indices. `start_motion_cache` ne traite plus un `QuizClip` seul comme un besoin de cache; un cache reste requis pour les éléments `text_audio.motion_elements` déjà pris en charge. Le cadrage partagé Ajuster/Remplir/Flou existant est réutilisé. Le sélecteur n’offre que `quiz-scanner-dynamic`, les ratios du manifeste incluent 9:16 et 16:9, et la conversion en calques est rangée dans **Avancé**.

Validation : `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` — 1 139 réussis, 0 échec, 4 ignorés; `cargo fmt` et `git diff --check` passent. Les tests couvrent le dessin egui sans cache, les géométries Ajuster/Remplir et l’absence de cache motion pour un quiz seul. Les correctifs JS/Pixi du rapport original restent inchangés. Le parcours live 60 i/s et un nouvel export depuis le build après ces changements Rust n’ont pas été vérifiés.

## Complément — cache natif, flou vidéo et anciennes pistes Quiz (17 novembre 2026)

La seconde passe a trouvé deux manques dans le plan exécuté : les calques natifs n’étaient pas redessinés au-dessus d’un cache motion déjà prêt, et le mode Flou utilisait une image de remplacement du Quiz au lieu de la vidéo située sur une piste inférieure. `native_playback/engine.rs` dessine maintenant les clips Texte et Quiz même lorsque le fond provient du cache. Le manifeste du cache garde les identifiants, pistes et horaires requis pour résoudre les ancres motion, mais neutralise le contenu et le style des overlays; l’édition du texte, de la question, des réponses ou du cadrage ne remplace donc pas l’image de fond. La version du moteur de cache passe à v5.

Le lecteur natif crée une texture floutée basse résolution à partir de l’image vidéo décodée de la piste inférieure active; le canevas Quiz au centre reste net. Les chemins Pixi et HyperFrames utilisent également le média inférieur comme fond du mode Flou, sans recopier le poster du Quiz. Un test Rust vérifie que deux images sources différentes produisent deux textures floutées différentes, et les tests Node vérifient le fond média inférieur pour Pixi/HyperFrames.

Le test Rust `quiz_blur_uses_the_nearest_visible_active_video_below_its_track` vérifie aussi la sélection de la piste vidéo inférieure active la plus proche, ignore une piste masquée, exclut un média hors durée et respecte le solo de piste.

L’Inspecteur d’une ancienne instance `quiz-scanner-dynamic` avec ses métadonnées permet maintenant **Restaurer en un seul clip Quiz**. La migration reprend la question, les trois choix, la bonne réponse, l’explication, la durée, les couleurs, le CTA et l’image indice lorsque leurs données sont valides. Elle supprime les calques membres, remplace leurs références dans les séquences et groupes, retire seulement les pistes d’instance vides et non partagées, et reste annulable. Si les paramètres nécessaires manquent ou sont invalides, elle refuse la conversion sans enregistrer de changement. Le test dédié vérifie la restauration, la suppression des pistes template et l’annulation complète.

Le test Rust de la suite complète a aussi révélé des erreurs dans les nouveaux tests — imports manquants et initialisation par mise à jour de structure d’un moteur qui implémente `Drop`. Les imports ont été ajoutés et le test initialise désormais le moteur par `Default` avant de régler son état. Le test complet passe ensuite.

### Preuves de cette passe

- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : 1 146 réussis, 0 échec, 4 ignorés.
- `node --test tests/quiz-composition-contract.test.mjs tools/studio-hyperframes-composition-render.test.mjs` : 15/15 réussis.
- `cargo fmt --check`, `git diff --check`, `node --check native/track-content-desktop/packaging/test-gui-snapshots.mjs` et `cargo build --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussis.
- Capture synthétique inspectée avec le binaire final, 1280 × 820 : [image du lecteur et de l’Inspecteur Quiz](../../work/agent-capture-quiz-audit-final-20261118-01/editing-studio-montage-video.png), reçu [snapshots.json](../../work/agent-capture-quiz-audit-final-20261118-01/snapshots.json). Empreinte PNG SHA-256 : `6ce939d29d10a27660cdeb25e4007e129d62eab9d7c1dd3c93de0c30014ad11f`; empreinte du binaire diagnostique : `0451a1fb0d4b67a38c34ff7d6a7bc4db06fba22e7e6610c863f5200effcc1e6a`. Le reçu marque `studioQuizFixture: true`, `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`. L’état de préparation reste visible dans l’aperçu au moment de la capture.

### Limites restantes

`agent-control.mjs status` ne trouve aucune session Desktop réelle. La capture est une fixture synthétique isolée, pas le projet utilisateur. Elle prouve l’affichage du Quiz, sa sélection et la présence de ses champs dans l’Inspecteur; elle ne prouve ni une lecture live à 60 i/s ni la parité visuelle avec un export final. Le paquet de release et l’action de conversion dans une fenêtre utilisateur n’ont pas été testés.
