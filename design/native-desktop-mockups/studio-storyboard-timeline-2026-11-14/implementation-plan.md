# Plan d’implémentation — timeline de conception

> **Plan historique remplacé le 15 novembre 2026.** Ses durées propres au storyboard, sa timeline séparée et ses limites audio sont conservées comme historique du prototype. La règle active est Composition SSOT avec lien explicite vers les ImageClip, synchronisation automatique et pistes V1/T1/A1/V2. Voir la [spécification actuelle](file:///C:/Users/kevin/.gemini/antigravity/brain/d39871a0-6056-44fa-b743-b732966da0a3/cahier-des-charges-timeline-synchronisee.md) et la [référence UI/UX active](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md#timeline-unifiée-composition-ssot-15-novembre-2026).

**Statut du plan historique :** le modèle autonome et l’interface décrits ci-dessous ne sont plus actifs. L’implémentation Composition SSOT est intégrée au Studio natif; `cargo fmt --check`, `cargo check` et six tests ciblés passent. La capture native et les gestes en fenêtre restent à qualifier; voir la [référence UI/UX active](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md#timeline-unifiée-composition-ssot-15-novembre-2026).

## Résultat visé

Dans **Studio de montage → Frame sélectionnée**, ajouter sous l’aperçu, la planche et Commentaires une timeline pleine largeur qui ordonne les scènes et leurs frames. L’utilisateur peut définir une durée, voir le préfixe dont les timecodes sont calculables, sélectionner une frame et scruber dans les durées connues. La frame active continue de piloter l’aperçu et les remarques par les mécanismes déjà en place.

La timeline est une projection du storyboard. Elle n’écrit pas dans la composition vidéo, n’utilise pas son playhead, et ne prétend pas aligner une frame avec un passage de Script, une voix ou une occurrence d’ImageClip.

## Décisions appliquées

Les points suivants sont des portes de décision, pas des raisons de différer la préparation. Les recommandations permettent de démarrer avec une portée maîtrisée.

1. **Précision et bornes.** Stocker des microsecondes entières; accepter les saisies par pas de 10 ms et imposer une durée minimale de 10 ms. Une durée et la somme du storyboard sont limitées à six heures. Les calculs de projection utilisent `checked_add`; les valeurs hors limites sont rejetées.
2. **Durée définie après un trou.** Une `duration_us = None` signifie que la durée propre à cette frame est inconnue. Dès qu’un trou survient, les débuts de toutes les frames suivantes deviennent inconnus, même si certaines de ces frames ont déjà une durée propre définie. Représenter alors séparément « durée à définir » et « durée définie, position inconnue »; ne pas effacer ni cacher une durée connue. Le détail partiellement calé de la maquette couvre seulement le cas où toutes les frames après F06 sont encore sans durée.
3. **Approbation de la planche.** Les durées n’altèrent pas l’image et ne révoquent pas l’approbation visuelle courante. Le changement n’incrémente pas la révision visuelle; un événement de timing distinct est enregistré.
4. **Annuler / Rétablir.** Une fin de glissement ou une validation numérique forme une action dans l’historique local de la timeline (100 étapes maximum). Ces actions ne touchent pas l’historique de composition.
5. **Réglages de vue.** Hauteur, zoom et défilement restent en mémoire de session. Le playhead et le trim temporaire sont réinitialisés au changement de projet; les zones de défilement sont isolées par identifiant de projet.

## Contrat du modèle et de la projection

- Ajouter `duration_us: Option<i64>` à `DesignFrame` et une colonne SQLite nullable du même nom à `studio_design_frames`. Les lignes existantes migrent avec `NULL`; aucune durée par défaut n’est inférée.
- Garder `start_us` et `end_us` calculés, non persistés. La source d’ordre est celle déjà chargée par `DesignStore::board`: `scene.sequence`, puis `frame.sequence`.
- Ajouter une projection pure et testable (nouveau module `editing_studio/design_timeline.rs`). Pour le préfixe continu dont chaque durée est connue, calculer `start_us` et `end_us` avec `checked_add`. À partir du premier manque, conserver l’ordre et les durées propres, mais marquer les positions comme inconnues.
- La projection expose au minimum les segments minutés, la file non positionnée, la durée connue du préfixe et les compteurs de durées définies / à définir. Les blocs de scène ne s’étendent que sur leurs intervalles connus.
- Le playhead est un état de vue facultatif (`Option<i64>`) dans `EditingStudioUiState`, jamais une valeur de `CompositionEditorState`. Une frame sans départ connu peut être sélectionnée, mais son clic ne crée ni ne déplace un timecode.
- Le frame ID actif se déduit de la révision actuellement sélectionnée dans `DesignUiState`; l’interface appelle `Workspace::select_design_revision` pour garder aperçus et commentaires synchronisés au lieu d’entretenir une deuxième sélection indépendante.

## Lots d’implémentation

### Lot 0 — contrat et découpage

**Fichiers :** cette fiche et `README.md` du dossier de conception.

- Décider les bornes numériques, le cas « durée connue / position inconnue », la portée de l’historique et l’effet sur l’approbation.
- Mettre à jour le détail de maquette si le nouveau statut de durée est retenu.
- Confirmer la limite de hauteur supérieure et le comportement lorsque l’espace vertical ne permet pas d’afficher à la fois le minimum des panneaux et le minimum de la timeline.

**Sortie :** règles stables que les tests de domaine et la GUI peuvent partager.

**Réalisé :** les décisions de durée, de lacune, d’approbation et d’historique sont figées et codées dans les lots suivants.

### Lot 1 — projection temporelle pure

**Fichiers :** nouveau `native/track-content-desktop/src/editing_studio/design_timeline.rs`; déclaration dans `editing_studio/mod.rs`.

- Définir les structures de projection sans dépendance à egui ni à `Composition`.
- Calculer l’ordre stable, le préfixe minuté, les fins et les durées cumulées avec des opérations contrôlées.
- Garder une durée déclarée après un trou sans lui attribuer de position absolue.
- Ajouter des tests pour planche vide, une scène et plusieurs scènes, toutes durées définies, manque au début/au milieu, durée définie après un manque, bornes min/max et dépassement arithmétique.

**Dépend de :** contrat du Lot 0. Ce lot permet de verrouiller la sémantique avant le rendu.

### Lot 2 — migration et service de persistance

**Fichiers :** `native/track-content-desktop/src/storage.rs`, `native/track-content-desktop/src/editing_studio/design.rs` et, si le type est exposé, `editing_studio/mod.rs`.

- Passer `CURRENT_SCHEMA_VERSION` de 12 à 13.
- Ajouter une migration v13 transactionnelle qui ajoute `studio_design_frames.duration_us` nullable et applique les contraintes numériques décidées au Lot 0. Les bases v12 conservent leurs lignes et valeurs; aucune conversion de fichier ni de composition JSON n’est requise.
- Charger la durée dans `DesignStore::board` et la reporter dans `DesignFrame`. Garder la désérialisation compatible avec les objets antérieurs où ce champ est absent.
- Ajouter au `DesignStore` une mutation cadrée par `project_id` et `frame_id`, qui revalide le contexte de projet canonique dans la transaction, l’appartenance de la frame et les bornes, puis enregistre ou efface la durée.
- Refuser une écriture périmée plutôt que remplacer une durée modifiée ailleurs. Un `operation_id` stable pendant les reprises rend la mutation idempotente; l’événement de timing distinct le conserve sans invalider l’approbation visuelle.
- Ne pas toucher à la version du JSON de composition, à `ImageClip` ou aux règles des douze images par scène.

**Tests de stockage :** ouverture/migration d’une fixture v12 avec frames réelles conservées et durées nulles; ouverture répétée en v13; définition/effacement d’une durée; refus de valeur invalide, d’un frame ID d’un autre projet et d’une écriture périmée; maintien de la révision et de l’approbation visuelles.

### Lot 3 — commande asynchrone et état de vue

**Fichiers :** `native/track-content-desktop/src/editing_studio/workspace/design_review.rs` et `workspace.rs`; nouveau sous-module de workspace seulement si l’état de timeline devient assez large pour justifier sa propre frontière.

- Ajouter une variante de mutation `SetFrameDuration` au pipeline asynchrone existant : requête identifiée par projet/frame/opération, worker `DesignStore`, résultat, génération et rafraîchissement de la planche.
- Distinguer les mutations liées à la révision sélectionnée des mutations de planche. Les mutations de commentaires/approbation gardent leur garde actuelle sur `selected_revision_id`; `SetFrameDuration` est lié au projet et au `frame_id`, avec une précondition sur l’ancienne valeur, et sa réponse reste valide si l’utilisateur change de sélection.
- Ajuster `select_design_revision` afin qu’une mutation de durée en attente ne bloque pas la navigation; conserver les gardes de cache périmé et de brouillon de commentaire non sauvegardé. Sérialiser les écritures de conception comme aujourd’hui; ne pas permettre deux changements de durée simultanés.
- Au succès d’une mutation de durée, recharger la planche en préservant la sélection finale, même si celle-ci a changé pendant l’écriture. Ne pas appliquer les réponses tardives à un autre projet.
- Garder le drag courant comme brouillon temporaire; ne lancer la mutation qu’au relâchement. Pour le champ numérique, commit à la validation, pas à chaque frappe.
- Au succès, remplacer le board depuis le stockage et recalculer la projection. À l’échec, restaurer la valeur persistée, afficher l’erreur dans le panneau de timeline, et proposer les actions de reprise/dismissal compatibles avec le pipeline actuel.
- Garder le zoom en préférence de session et le défilement horizontal dans un état isolé par projet. Réinitialiser le playhead, l’origine et l’aperçu du scrub, le trim temporaire, le dialogue de durée et les retours de worker quand `project_id` change.
- Pendant un scrub, garder un `scrub_preview_revision_id` temporaire pour l’image à gauche; ne pas muter `selected_revision_id` à chaque échantillon du pointeur. Au relâchement, appeler `Workspace::select_design_revision` une fois pour committer la frame finale et charger ses commentaires. Un clic simple continue d’actualiser immédiatement la sélection et les commentaires.
- Après l’ajout d’une durée, recalculer tous les débuts suivants depuis la projection; ne pas conserver un cache d’intervalles devenu obsolète.

**Tests d’état :** mutation unique en fin de geste; erreur et reprise; rafraîchissement après succès; changement de sélection pendant le worker; changement de projet pendant le worker; sélection d’une frame non minutée sans déplacement du playhead.

### Lot 4 — composant egui et intégration responsive

**Fichiers :** nouveau `native/track-content-desktop/src/app/editing_studio_design_timeline_ui.rs`; `app.rs` pour la déclaration; `app/editing_studio_editor_ui.rs` pour le placement; `app/app_state.rs` pour la hauteur et la prévisualisation temporaire; `app/editing_studio_design_ui.rs` pour le frame en prévisualisation et la révélation de la carte sélectionnée; `app/panel_resize.rs` si le séparateur horizontal doit être ajouté au helper partagé.

- Rendre un composant autonome : en-tête, durée connue, compteur, zoom, règle, rangée Scènes, rangée Frames et file non positionnée.
- Garder les couleurs et polices du thème actuel. Réutiliser seulement les utilitaires de règle/timecode qui n’importent pas l’état de composition; si les fonctions existantes sont trop liées à `Composition`, extraire une petite géométrie commune plutôt que coupler storyboard et montage.
- Ajouter la timeline sous l’ensemble supérieur de Frame sélectionnée et sous Commentaires, sur toute la largeur utile. Ne pas l’insérer dans `frame_review_stage_panel`, qui ne couvre que l’aperçu et la planche.
- Proposer 220 points au départ, plage 168–320 points. Calculer la hauteur à partir de l’espace réellement disponible; en manque de place, préserver les panneaux et rendre leur contenu défilant avant de laisser la timeline sortir du viewport.
- Étendre le resize partagé pour un séparateur horizontal avec curseur vertical et nom accessible clair. Respecter les minimums lorsque l’écran passe de trois colonnes à l’empilement existant.
- Pour les blocs minutés, mapper temps↔x dans la zone visible; calculer des graduations lisibles en fonction de la largeur, garder le temps sous le pointeur avec `Ctrl` + molette et aligner le playhead sur les pixels selon le DPI.
- Lors d’un clic ou d’un scrub dans un intervalle connu, sélectionner la révision courante, mettre à jour l’aperçu et les commentaires, puis révéler la carte correspondante dans la planche. N’avancer ni le playhead ni la révélation si `select_design_revision` refuse la sélection. Lors d’un clic sur un bloc à position inconnue, synchroniser seulement la sélection.
- Pendant le scrub, mémoriser le playhead d’origine et changer l’aperçu avec l’ID temporaire sans lancer une série de chargements de commentaires; au relâchement, committer une seule sélection et laisser `select_design_revision` charger les commentaires de cette frame. En cas de refus, restaurer le playhead d’origine et enlever la prévisualisation temporaire.
- Ajouter une demande explicite de révélation à `board_inline_ui` : son `ScrollArea` vertical actuel ne fait pas défiler automatiquement vers une frame sélectionnée hors écran. Le scroll doit suivre une sélection venant de la timeline sans réinitialiser le défilement à chaque frame déjà visible.
- Rogner uniquement la fin d’une frame. Le drag affiche une prévisualisation locale, s’aligne au pas décidé et persiste une fois au relâchement. Le champ « Définir la durée… » donne une voie clavier équivalente. Aucun déplacement horizontal libre de frames ni bouton Lecture.

**Tests de géométrie/UI :** règles de calcul du layout à 1280×820, 980×780 et en empilement étroit; bornes de hauteur; placement des scènes, frames, graduations et playhead; clic, scrub, révélation automatique d’une carte hors écran, chargement final des commentaires, début de drag, relâchement et saisie clavier via les événements egui synthétiques déjà employés dans les tests UI.

**Raccordé :** le clic/scrub et la file non positionnée transmettent une demande de révélation à `board_inline_ui`; la sélection cible la carte et le scroll est propre au projet.

### Lot 5 — cohérence, validation et documentation

**Fichiers :** `design/native-desktop-mockups/studio-storyboard-timeline-2026-11-14/README.md`, `native/track-content-desktop/docs/interface-ui-ux-reference.md`, et le présent plan.

- Vérifier que la sélection depuis la planche et depuis la timeline converge vers la même révision et que les commentaires restent ciblés sur cette révision.
- Vérifier que rafraîchissement externe, migration, erreur de registre, projet sans planche et frame dont le fichier image manque ne créent aucun timecode ou media implicite.
- Mettre à jour captures et contrat après le code; distinguer captures synthétiques et fenêtre Desktop reliée à un projet canonique valide.
- Documenter les choix finaux, le schéma v13 et les états d’erreur. Conserver les limites: aucune liaison au Script/voix/composition et aucune waveform dans cette version.

## Matrice de vérification à l’implémentation

| Couche | Vérification attendue |
|---|---|
| Projection | Ordre par scène/frame; cumul exact; trou de durée sans positions inventées; durées explicites après le trou conservées; dépassement rejeté. |
| SQLite | Migration 12→13 sans perte; `NULL` pour l’ancien contenu; transaction sûre; validation projet/frame; écriture et effacement idempotents. |
| Workspace | Worker asynchrone, erreurs visibles, reprise, abandon d’un résultat après changement de projet, une seule écriture par geste. |
| egui | Sélection/scrub, poignée, saisie clavier, zoom/ajuster, défilement et splitter accessibles; aucun changement au montage vidéo. |
| Fenêtre Desktop | Captures à 1280×820 et 980×780, petite hauteur, colonnes empilées, et au moins un DPI supérieur à 1; projet de test valide ou profil isolé. |
| Régression | `cargo fmt --check`; tests ciblés de `storage`, `design`, projection, workspace et layout; `cargo check -p track-content-desktop`; suite native pertinente; capture post-build comparée à la baseline. |

La session live observée pendant la conception affichait un identifiant de projet absent du registre canonique actif. Elle ne doit pas servir de fixture pour valider les mutations. Les tests de persistance doivent utiliser des bases et projets temporaires isolés; l’essai en fenêtre doit utiliser un projet de test enregistré et vérifié.

**État de validation de l’audit du 14 novembre 2026 :** le format Rust et `git diff --check` passent; le `cargo check` final passe avec un avertissement préexistant. Sur 1 006 tests natifs, 996 passent, 6 échouent hors storyboard et 4 sont ignorés. Les tests de projection, durée, migration v13, migration au réouvert d’un schéma v7 et les cinq tests de géométrie/conversion/sélection du panneau passent. La capture live n’a pas pu être faite : `agent-control status` indiquait `running: false`. Voir le [rapport d’audit](audit-2026-11-14.md) pour les noms des échecs et les limites.

## Définition de terminé

- Une frame ancienne reste sans durée après migration et apparaît dans la zone non minutée.
- Une durée enregistrée survit au redémarrage et le préfixe connu se recalcule de façon déterministe.
- La sélection, le scrubbing et les commentaires restent synchronisés; une position inconnue reste explicitement inconnue.
- Un drag produit une seule écriture; les valeurs impossibles ou périmées donnent une erreur compréhensible et ne corrompent pas la planche.
- L’approbation visuelle n’est pas modifiée par le timing, selon le contrat retenu.
- Les vues large, compacte et empilée préservent les panneaux et les contrôles accessibles.
- Le build et les validations passent; la fenêtre Desktop post-build a été observée, et les limites non testées sont consignées.
