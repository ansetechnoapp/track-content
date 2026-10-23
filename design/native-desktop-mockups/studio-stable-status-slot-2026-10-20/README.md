# Studio de montage — statut sans saut de mise en page — 20 octobre 2026

## Réouverture — 21 octobre 2026

La deuxième vidéo utilisateur (`20261020-2242-50.9276290.mp4`, 1182 × 1028, 30 images/s) invalide la conclusion de stabilité précédente. Les [états vide](followup-2026-10-21/baseline-idle.png) et [actualisation](followup-2026-10-21/baseline-pending.png) montrent que les onglets descendent de 14 pixels quand le statut apparaît. Le viewport de l’aperçu change alors de hauteur et son image se recadre. La maquette existante reste la cible de correction; aucune nouvelle organisation des contrôles n’est proposée.

Le code egui 0.33.3 confirme la cause : `allocate_ui_with_layout` ne réserve que le `min_rect` effectivement occupé par ses enfants, même si une taille lui a été demandée. La ligne vide se rétracte donc. La correction doit allouer explicitement le rectangle dans le parent avant de dessiner son contenu, puis vérifier les coordonnées du contenu suivant pour les états vide, actualisation et erreur. La compilation du premier changement ne constituait pas une vérification de cet invariant.

## Correction vérifiée — 21 octobre 2026

Le composant `review_status_ui` alloue maintenant son rectangle avec `allocate_exact_size`, puis dessine dans un enfant qui ne modifie plus l’allocation du parent. Son contenu est limité à ce rectangle; les messages sont tronqués sur une ligne. L’erreur garde la priorité, son infobulle et le bouton « Réessayer ». Ce composant précède toutes les vues du Studio.

**Audit du code :** le parent conserve la même position de curseur et la même taille disponible dans les états vide, actualisation et erreur longue. Un test de régression a échoué avec l’ancienne allocation, puis réussi avec la correction : 30 états successifs à chacune des largeurs 320, 480, 1182 et 1920 points. La compilation réelle `cargo build --locked --offline --jobs 1 --bin track-content-desktop` réussit sous le verrou Cargo partagé, avec 43 avertissements du projet. Les journaux [avant](../../../work/studio-jitter-20261020/regression-before.json), [après](../../../work/studio-jitter-20261020/regression-after.json) et [build](../../../work/studio-jitter-20261020/build-after.json) conservent les résultats.

**Revue visuelle live :** le binaire debug reconstruit a été lancé et identifié par PID 28628, session `801bc4b7-ebcc-4160-a5be-d9a214ff91d6`, SHA-256 `c4fcaca6dd5d931bd6b0cf3e0e8b73e5594534f3bd1c50077a849a848f5b12e3`. La fenêtre réelle a été réglée à 1182 × 1028, comme la vidéo. Sur 16 captures de **Frame sélectionnée**, les pixels des onglets restent à Y=235 et ceux du panneau de commentaires à Y=303, que le statut soit [visible](followup-2026-10-21/verified-pending.png) ou [vide](followup-2026-10-21/verified-idle.png). L’étendue horizontale mesurée des onglets reste X=12–1171 dans toutes les captures. Les [mesures](followup-2026-10-21/live-measurements.json) et le [manifeste du binaire et des captures](../../../work/studio-jitter-20261020/live-captures.json) permettent de retrouver les preuves.

Trois captures supplémentaires pour chacune des vues **Texte/Audio**, **Lecteur vidéo** et **Timeline**, puis une capture du retour à **Frame sélectionnée**, conservent aussi la même géométrie des onglets : [mesures des vues](../../../work/studio-jitter-20261020/view-measurements.json). Les états Texte/Audio et Timeline observés sont sans Composition; aucune Composition n’a été créée. Le logiciel reste ouvert sur Frame sélectionnée. La validation porte sur les conteneurs natifs; aucun échec métier n’a été provoqué pour faire apparaître une erreur live.

## Demande

L’utilisateur signale que l’écran du Studio de montage se déplace de haut en bas en boucle dans le logiciel. La vidéo jointe (`20261020-2159-17.7337533.mp4`) montre brièvement le message « Actualisation des données du Studio… » avant les onglets. Les onglets et le contenu se décalent quand cette ligne apparaît ou disparaît.

## Revue avant code

- **Capture de référence :** `baseline-user-video-frame-04s.png`, extraite de la vidéo à 4 s, sans message de statut. Elle conserve l’état réel fourni, mais ne révèle pas l’identité du build.
- **Preuve du statut :** `evidence-user-video-pending-status-03_60s.png`, recadrage à 3,60 s où le message est visible. Une fenêtre Terminal couvre une partie de l’application; le statut, la barre d’onglets et le décalage restent visibles.
- **Code observé :** `native/track-content-desktop/src/app/editing_studio_ui.rs`. La ligne de statut est ajoutée conditionnellement juste avant le rendu des onglets et du contenu.
- **Proposition :** `status-slot-mockup.svg` montre les deux états avec un emplacement de même hauteur. Le statut peut changer, mais la position des onglets et du contenu reste identique.

## Spécification d’implémentation

Réserver en permanence une seule ligne de statut, dimensionnée pour le libellé et le bouton « Réessayer ». Afficher l’erreur prioritaire ou le message d’actualisation dans cette ligne; la laisser vide quand il n’y a aucun statut. Garder les erreurs sur une seule ligne et révéler le texte intégral au survol. La hauteur et la marge sous cette ligne ne doivent dépendre d’aucun de ces états.

## Premier essai — validation statique du 20 octobre

Le premier essai visait une ligne réservée en permanence, mais employait `allocate_ui_with_layout` dont la taille n’est pas une réservation ferme. Cette implémentation a été invalidée par la deuxième vidéo et remplacée lors du suivi du 21 octobre.

`rustfmt --edition 2024 --check --config skip_children=true` et `git diff --check` réussissent pour le fichier source. `cargo check --locked --offline --jobs 1 --bin track-content-desktop` réussit sous le scheduler avec le verrou `cargo-target:native-track-content-desktop`; Cargo relève 43 avertissements dans le projet. Aucun test n’a été lancé. La maquette est un rendu vectoriel déterministe, pas une capture du binaire; l’identité du build de la vidéo reste inconnue et aucune capture live post-build n’est revendiquée.
