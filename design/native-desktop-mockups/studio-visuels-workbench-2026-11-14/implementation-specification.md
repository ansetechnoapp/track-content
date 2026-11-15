# Contrat d’implémentation — Visuels

## Intention

Faire de **Studio de montage → Visuels** l’espace de réception, d’inspection et d’arbitrage des médias liés au script. La composition de montage reste isolée jusqu’au transfert explicite d’un placement approuvé. Le navigateur, le panneau Projets, les contrôles de sauvegarde et les parcours de récupération existants restent disponibles.

## Disposition proposée

- Garder le shell Desktop, la navigation globale et la largeur du panneau Projets tels quels.
- Renommer le libellé visible de la vue `ScriptVisuals` en **Visuels**; conserver la variante Rust interne.
- Dans la vue, proposer deux sections locales : **Visuels** et **Script & Passages**. La seconde conserve les outils existants de copie, découpage, ré-ancrage et validation du minutage.
- Dans **Visuels**, afficher la galerie à gauche et l’inspecteur à droite; réserver une mini-timeline indépendante en bas.
- À 1280 px et plus, utiliser trois colonnes de cartes et un inspecteur latéral. À 980 px, réduire la galerie à deux colonnes et garder un inspecteur d’au moins 286 points. Sous la largeur permettant ces deux panneaux, les empiler et garder les commandes accessibles sans masquer la timeline.
- Garder la timeline visible avec deux rubans : **Script / Voix** au-dessus, **Visuels** en dessous. Les passages non illustrés restent des cibles hachurées. Les clips visuels sélectionnés montrent leur vraie miniature.

### Références visuelles capturées le 14 novembre 2026

La fixture native `script-visuals` a été capturée à **1280 × 820** et **980 × 780**. Les deux manifestes confirment `fixtureRevisionUnchanged: true`, `actionParityTested: false` et `releasePackageTested: false`; aucun projet, script, média ou montage réel n’a été chargé.

| Format | Capture actuelle | Maquette déterministe |
|---|---|---|
| 1280 × 820 | [Capture de référence](baseline-current-clean-1280-820/editing-studio-script-visuals.png) · [manifeste](baseline-current-clean-1280-820/snapshots.json) | [Workbench proposé](mockup-current-1280-820.png) |
| 980 × 780 | [Capture de référence](baseline-current-clean-980-780/editing-studio-script-visuals-compact.png) · [manifeste](baseline-current-clean-980-780/snapshots.json) | [Workbench compact proposé](mockup-current-980-780.png) |

La vue actuelle répartit **Script & Passages**, **Recherche & aperçu** et **Inspecteur & transfert** en trois panneaux; son format compact empile ces fonctions derrière des onglets et repousse une partie du transfert sous la timeline. La maquette remplace le contenu Studio sous la barre native, réduit les onglets globaux à une ligne compacte, met la galerie et l’inspecteur côte à côte et conserve la timeline indépendante au bas de la fenêtre.

Les PNG de maquette sont un **rendu de structure déterministe** posé sur les captures actuelles. Les paysages dans les cartes sont synthétiques; ils ne représentent pas des médias de production et ne sont pas des captures d’une implémentation déjà réalisée. Voir le [README du dossier](README.md) pour les dimensions, le renderer et la liste du handoff.

## Galerie et import

- Chaque carte indique le titre, l’origine, le rôle de recommandation, la durée source ou suggérée, le fournisseur et l’état du média. Les valeurs inconnues restent explicitement inconnues.
- Les origines `agent`, `user_submitted` et `unknown` sont distinctes du rôle `recommended`, `alternative` ou `unspecified`.
- La tuile d’import appelle le traitement local existant après dépôt d’un fichier. Hash, inspection et aperçu restent asynchrones, annulables et liés au projet, à la génération, au candidat, au chemin et au hash.
- L’import Agent d’un média local vérifie le chemin final via le handle ouvert sur Windows et Linux; il échoue fermé sur les plateformes où cette preuve par handle n’est pas disponible.
- Le collage d’une URL de page conserve une référence/provenance; il ne déclenche ni scraping ni téléchargement arbitraire. Une URL directe média ne peut être acquise que par un chemin réseau séparé, borné et vérifié.
- Les vignettes se décodent hors du thread UI. Le cache LRU de galerie est plafonné à 48 entrées et 64 Mio de pixels RGBA; la texture de lecture vidéo demeure hors de ce cache.
- Les filtres **Tout**, **Agent** et **Mes médias**, ainsi que la recherche, ne changent ni les données ni les statuts.

## Inspecteur, décisions et swaps

- Sélectionner une carte synchronise l’inspecteur et place le curseur sur son placement, s’il existe. Sélectionner un bloc timeline sélectionne sa carte.
- L’inspecteur montre le passage exact, les timecodes disponibles, le pourquoi éditorial, la source et chaque champ de droits/provenance. Aucun champ manquant n’est inventé.
- L’aperçu local vidéo utilise un décodeur FFmpeg dédié au candidat sélectionné, jusqu’à 1280 × 720, avec canal borné à deux images RGBA et cadence plafonnée à 15 i/s. Lire/Pause et Boucle pilotent le vrai média. Une erreur, une annulation ou un candidat périmé n’est pas interprété comme une fin de média en boucle.
- **Valider ce plan** passe le placement de `proposed` à `approved`; cette validation narrative n’accorde pas de droits d’usage.
- **Remplacer** ou déposer un média sur un bloc transfère le placement au candidat choisi et conserve l’ancien candidat dans la galerie avec le rôle `alternative`. Aucun candidat ni reçu n’est supprimé.
- **Mettre en réserve** marque le placement `reserved`; il reste visible dans la galerie et n’est ni affiché dans le ruban des plans actifs ni transférable.
- Les candidats Agent arrivent en `proposed`, minutés `estimated` et `timing_needs_review`. Le remplacement, le statut de droits, et le transfert ne sont pas décidés par le seul import Agent.

## Timeline et temps

- Toutes les positions persistées sont en microsecondes entières. La conversion pixels/temps reste locale à la vue.
- Le curseur de lecture est propre au document Visuels; cliquer/glisser dans la règle le déplace. Les clics sur un bloc conservent la sélection de placement.
- Déplacer et étirer un bloc mettent à jour seulement le document Visuels. Le début et la fin sont bornés par le passage, la durée du document et les limites de source.
- L’aimantation utilise une grille de frames calculée avec `fps_num/fps_den` en arithmétique entière, puis les frontières des passages, les autres bords de placement et le curseur quand ils se trouvent dans le seuil visuel.
- Un placement vidéo ne dépasse pas la durée disponible depuis `source_in_us`; la durée minimale est une frame à la cadence de destination valide.
- Les cues de mots ne sont surlignés que s’ils possèdent des bornes temporelles validées. Les timecodes estimés sont toujours signalés comme à vérifier.
- `Ctrl + molette` change l’échelle; **Tout voir** inclut tous les passages/placements. Les gestes ont des commandes clavier ou boutons accessibles en complément.

## Import Agent et synchronisation externe

- L’import structuré demeure append-only et atomique. Les conflits de révision échouent sans remplacer les modifications existantes; le même `request_id` normalisé et le même contenu rejouent le reçu exact.
- La synchronisation sonde l’identité `(document_id, revision)` hors thread UI, liée au projet et à la génération active. Si l’éditeur est propre et inactif, il recharge la nouvelle révision et actualise galerie/timeline. Si des changements locaux existent, il les conserve et présente le conflit avec rechargement explicite et copie de sauvegarde.
- Le chat reçoit seulement un court résumé de livraison; les médias, variantes et justifications sont présentés dans Visuels.

## Transfert et invariants

- Un placement ne peut être envoyé à Montage que s’il est `approved`, que ses droits sont confirmés et que la source locale, son empreinte, le passage, le minutage, la composition, la piste et les bornes satisfont les précontrôles existants.
- Le transfert réutilise la préparation transactionnelle, la récupération/réconciliation, le reçu exact et l’annulation existants. Le document Visuels et la composition ne deviennent pas une transaction unique artificielle.
- Un transfert global exécute les placements éligibles de façon séquentielle et présente les reçus/échecs individuellement. Un échec partiel ne masque pas les transferts déjà validés.
- Les changements d’onglet, le rechargement, le changement de projet et le transfert gardent les gardes de travail non enregistré et d’opération en cours.

## Points d’intégration existants

- Route de vue : `app/editing_studio_editor_ui.rs` pour le label et le dispatch; `app/editing_studio_script_visuals_ui.rs` pour la page Visuels et ses états.
- Document et CAS : `editing_studio/script_visuals.rs`, `editing_studio/script_visuals_store.rs` et `StudioStore::script_visual_document_identity`.
- Import local : `start_candidate_import`, `build_local_candidate_cancellable`, `decode_candidate_preview`, `poll_candidate_preview` dans `app/editing_studio_script_visuals_ui.rs`.
- Lecture locale FFmpeg : helpers de lecture et de reaper dans `app/artifact_preview_ui.rs` et `VideoPreviewPlayer` dans `app.rs`; l’état du candidat doit rester séparé des lecteurs Média/Artefact.
- Interaction timeline de référence : snap/trim dans `app/editing_studio_text_audio_ui.rs` et glissement dans `app/editing_studio_audio_ui/timeline.rs`. Ces logiques servent d’exemples; aucune ne doit muter la composition depuis Visuels.
- Transfert durable : `editing_studio/script_visuals_transfer.rs`; conserver la préparation, le commit, les reçus, la récupération et l’annulation déjà implémentés.

## Contrôles de recette

- Tests unitaires du modèle et du transfert : anciennes données sans nouveaux champs, valeurs proposées/approuvées/en réserve, cues temporels, arrondis rationnels et erreurs de bornes.
- Tests d’import Agent : schéma fermé, UUID canonique, CAS, replay idempotent, offsets Unicode, limites d’octets, hash et confinement du handle local.
- Tests LRU : borne 48 entrées/64 Mio et réutilisation de texture sans décodage synchrone.
- Captures diagnostiques des vues synthétiques à 1920 × 1080, 1280 × 820 et 980 × 780, avant et après implémentation.
- Une capture prouve seulement le rendu framebuffer; elle ne prouve ni clics, clavier, lecture WebView2/CEF ni transfert réel. Les gestes seront validés par tests ciblés ou parcours dédié sur un projet de test explicitement identifié.
