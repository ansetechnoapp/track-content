# Motion Studio — comparaison du code natif et reprise v5.12

## Preuves et limites des captures

- Build natif `gui-diagnostics`, SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`, viewport 1600 × 1000.
- [État actif](../observations/build-current/module-motion-current-v512-active.png) : fixture temporaire `gui-fixture`, draft `GUI-FIXTURE-DRAFT`, révision 1, sans média, séquence sélectionnée, demande ni résultat.
- [État sans projet actif](../observations/build-current/module-motion-current-v512-empty.png) : fixture Motion non sélectionnée.
- Le [manifeste](../observations/build-current/module-motion-current-v512-manifest.json) conserve hashes, profil, états, viewport et résultats du diagnostic. `fixtureRevisionUnchanged` est vrai; aucune opération, tâche ou décision n’a été créée. `actionParityTested` et `releasePackageTested` restent faux.
- Le profil diagnostique utilise le thème automatique de l’hôte, affiché clair dans ces captures. Les propositions gardent le thème sombre des images natives fournies par l’utilisateur. Ce choix de palette n’altère pas les textes ni l’état de la fixture.

Le rendu actif capture un brouillon vide, pas une création en cours. L’image « Maison » ci-dessous illustre le résultat exact du bouton natif « Preset pro · Maison 5 s » selon le modèle courant; elle n’est ni une capture du build ni une donnée de l’utilisateur. Aucun média, préflight, manifeste, WebM, MP4 ou résultat d’opération n’est inventé.

## Sources de vérité

- Écran natif : `native/track-content-desktop/src/app/motion_ui.rs::motion_module_screen`.
- Brouillon, familles, formats, couleurs, modes et valeurs par défaut : `native/track-content-desktop/src/motion.rs` et `native/track-content-desktop/resources/motion-catalog.v1.json`.
- Prévisualisation egui : `native/track-content-desktop/src/app.rs::paint_motion_preview`.
- Statut de portage et catalogue des contrôles : `native/track-content-desktop/src/tool_catalog.rs`, entrée `motion`.
- Actions partagées de templates et d’overlays : `native/track-content-desktop/src/tool_catalog.rs` et `tools/agent-script-registry.mjs`.
- Ancienne proposition v5 projectless : [module-motion.png](../v5-focus-workspace/native/module-motion.png).

## État réellement capturé

| Zone | Valeur observée ou confirmée dans le modèle |
|---|---|
| Contexte actif | `gui-fixture`, titre « Diagnostic natif — fixture synthétique », révision 1; draft lié `GUI-FIXTURE-DRAFT`. La relation est synthétique et isolée. |
| Brouillon Motion par défaut | `selected_key` vide, `montage` vide, `active_view = editor`, format `9:16`, aucun draft de scène et aucun média. |
| Contrôles du haut | `Preset pro · Maison 5 s`; `Éditeur de séquence`; `Montage · 0`; format; import/export de configuration; `Préparer un rendu WebM…` désactivé par `snapshot.validate()`. |
| Bibliothèque | 53 séquences, recherche, familles et titres exacts du catalogue. La UI les rend en groupes horizontaux qui se replient sur plusieurs lignes. |
| Aperçu | `Aucune séquence active`; invitation à choisir une animation. Le painter n’affiche pas de canevas tant qu’aucune séquence n’est sélectionnée. |
| Contexte partagé | Le dock `Infos projet` reste à droite et répète description, statut de portage, projectId et liaison CapCut; Terminal et Navigateur sont des docks séparés du module. |
| Sans projet actif | Le code conserve l’accès au bouton des 123 templates HyperFrames, affiche `CONTEXTE REQUIS`, explique que le brouillon est isolé par projet et offre `Choisir un projet natif…`. Il ne montre pas l’éditeur, ses imports/exports ni le rendu. |

## Comparaison visuelle

La capture active actuelle conserve le rail d’icônes, le catalogue complet des modules adjacent, les onglets d’écrans en haut et le dock de contexte fixe. La page Motion utilise presque toute la largeur centrale : le sélecteur 53 scènes est un ensemble horizontal de liens groupés, puis l’éditeur et ses raccourcis s’empilent dans la page. La capture du profil sans projet montre une carte de garde basse, tandis que le dock droit garde sa propre fiche.

Les maquettes [v5.12](native/motion-library-empty-active.png) et [v5.12 projectless](native/motion-needs-project.png) recomposent cette hiérarchie. La navigation primaire devient une seule rail lisible; l’espace Motion prend la largeur de travail; la bibliothèque devient une liste verticale; le canevas prend la colonne centrale; un inspecteur se trouve à droite; le montage est visible dans une bande basse. Le contexte `projectId`/`draftId` est condensé dans l’entête plutôt que répété dans un dock permanent. Les boutons `Infos projet`, `Navigateur`, `Panneau bas` et `Terminal` restent accessibles dans la barre native. Le catalogue général reste derrière l’entrée `Modules`.

Ce n’est pas une recoloration du formulaire actuel : l’architecture « rail global + liste de scènes + scène plein cadre + inspecteur + montage » remplace le catalogue latéral permanent, les groupes de liens horizontaux, l’aperçu au-dessus des réglages et la longue page de raccourcis.

### Valeurs du preset démontré

Le bouton « Preset pro · Maison 5 s » exécute actuellement `select("house-5s-pro")`, choisit `9:16`, remplace le montage par cette séquence et active la vue éditeur. Les deux maquettes [Contenu](native/motion-house-preset-content.png) et [Style](native/motion-house-preset-style.png) reflètent les valeurs de `MotionSceneDraft::for_sequence` et `default_values` :

| Champ | Valeur du code |
|---|---|
| Surtitre | `PROJET MAISON · 5 S` |
| Titre principal | `UNE MAISON / QUI BOUGE.` |
| Sous-titre | `De l'idée à la visite, en un mouvement.` |
| Badge de scène / personnage | `TRAJECTOIRE 01` / `👩` |
| Format, montage, durée | `9:16`, une séquence, 5 secondes |
| Variante, palette, police | `1/6`, `Spectrum`, `Space Grotesk` |
| Fond, couleurs | `gradient`, `#080a12`, accent `#ff385c`, secondaire `#00d4ff` |
| Animation, intensité, transparence | `smooth`, `72 %`, désactivée |
| Médias | image, vidéo et audio absents |

## Corrections et propositions à valider

1. **Respecter le format du canevas.** Le format de brouillon `9:16` est réel, mais `paint_motion_preview` réserve actuellement un viewport de rapport fixe 16:9. La maquette suit le format vertical choisi. Il faut faire correspondre le cadre d’aperçu à `snapshot.format`, garder le cadrage centré et vérifier les trois formats `16:9`, `1:1`, `9:16`.
2. **Désactiver un ajout sans séquence.** Dans l’éditeur actuel, le bouton d’ajout au montage est visible même si `selected_key` est vide; son clic ne fait rien. La proposition le désactive tant qu’aucune scène n’est sélectionnée.
3. **Préserver la différence entre demande, préflight et rendu.** `Préparer un rendu WebM…` persiste d’abord le brouillon, crée un JSON dans `agent-inputs` et appelle le préflight en lecture seule. Le rendu exige ensuite une confirmation Desktop et un hash de préflight correspondant. La maquette ne présente pas un WebM comme déjà créé.
4. **Garder l’état de portage consultable.** Le dock actuel expose une description de capacité longue. L’inspecteur allégé ne doit pas perdre ces informations; elles doivent rester disponibles depuis `Infos projet`/l’aide du module, sans prendre une colonne permanente pendant l’édition.

Les onglets `Contenu`, `Style`, `Médias`, la bibliothèque verticale, la bande de montage persistante et la rail primaire avec libellés sont une nouvelle organisation proposée. Les contrôles qu’ils regroupent existent déjà dans le code, sauf le changement de ratio du painter et le garde de bouton signalés plus haut. Le montage en bande réutilise sélection, ajout, déplacement haut/bas et retrait; il n’ajoute pas de glisser-déposer.

### Mouvement d’interface proposé

- Sélection de scène : simple accent de sélection en 100–140 ms; garder les rangs de la liste stables.
- Changement d’onglet d’inspecteur : fondu discret de 120 ms, sans déplacer le canevas.
- Changement de format : recalcul du cadre en 160–200 ms avec le centre fixé; ne pas animer les champs ni le contenu texte.
- Lecture de l’aperçu : laisser l’animation de scène porter le mouvement; aucune animation de fond en boucle au repos.
- Respecter les préférences système de réduction du mouvement si le shell natif les expose; en cas de réduction, appliquer les états sans transition.

## Limites du travail livré ici

Cette passe fournit un audit fidèle du défaut, deux captures diagnostiques du build actuel et quatre compositions proposées. Elle ne modifie pas le code Rust ou React, ne démarre aucune commande de rendu et ne valide pas les actions end-to-end. Les états d’édition persistée, import/export, scène jouée, erreur, média vérifié, préflight, confirmation/rendu, résultats, montage multi-scènes et espace HyperFrames à 123 templates restent à auditer. Le `/goal` de refonte native reste actif. L’application React métier `/tools` est explicitement exclue; le shell natif Outils web, WebView2 et les docks restent dans le périmètre global.
