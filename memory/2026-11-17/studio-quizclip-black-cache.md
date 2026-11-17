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
