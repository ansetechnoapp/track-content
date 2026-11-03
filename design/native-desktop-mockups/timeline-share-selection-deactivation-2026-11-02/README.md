# Désactiver « Sélection de passages » — 2 novembre 2026

## Constat observé

La capture native live `baseline-live.png` montre le Studio de montage en **Montage vidéo**, à 1920 × 1032 pixels avec `pixels_per_point = 1`. Le status au même instant indique `timeline_share_selection.enabled = false`, deux cibles de type clip, `selected_clip_id = null`, montage propre et aucune sauvegarde en cours. Les deux clips restent pourtant bordés en turquoise et marqués **A/B**. La capture prouve cet état rendu; elle ne prouve pas le clic qui l’a précédé.

Le PNG provient de `agent-control snapshot`, SHA-256 `a63cc34e3431ddd6a869c8ce74236b3bc754a5624f79abbaf7614361628d77f3`. Les vues CEF intégrées ne font pas partie de son framebuffer; le changement étudié est dans la timeline egui.

## Décision d’interaction

Le second clic coupe le mode de sélection et rend aussitôt les gestes normaux à la timeline. Il masque les plages de partage, badges A/B et contours de cibles des clips. Il ne cache, ne déplace ni ne supprime aucun clip de la composition. La liste de cibles demeure disponible pour **Partager cette sélection** tant que le montage n’a pas changé.

Quand le mode est inactif et que des cibles restent mémorisées, l’action **Partager cette sélection** affiche leur nombre, par exemple **Partager cette sélection · 2**. Le nombre est à l’extérieur des pistes : il conserve le contexte du partage sans employer les états visuels de sélection d’un clip de montage.

Une modification de la composition invalide la liste conservée selon le contrat existant, afin d’éviter des références de partage périmées. Le message de cette invalidation doit rester visible.

## Maquette pré-code

- `proposal.png` est une composition déterministe du framebuffer baseline et de `proposal-overlay.svg`. Dans les deux rectangles de clips ciblés seulement, les pixels d’accent du contour sont neutralisés; le SVG couvre les badges A/B et ajoute le compte sur l’action de partage. L’image montre l’état inactif après le second clic; ce n’est pas une capture post-build.
- `proposal-overlay.svg` décrit le retrait des badges A/B et le nombre de cibles sur l’action de partage.
- Les libellés, tailles, densité, shell, panneaux et médias visibles proviennent de la capture live réelle. La maquette ne change que les états recensés ci-dessus.

## Contrat d’implémentation

| Surface | Comportement |
|---|---|
| Mode actif | Les cibles de partage sont visuellement identifiées et éditables par les gestes du mode. |
| Mode inactif | Aucun badge A/B, contour de cible ou voile de plage n’est peint sur les clips. Les commandes habituelles restent accessibles. |
| Composition | Tous les clips restent dessinés à leur position et avec leur contenu inchangés. |
| Liste de partage | Les cibles restent dans `TimelineShareSelection`; le bouton de partage expose leur nombre hors des pistes. |
| Édition après désactivation | Une vraie édition invalide les cibles attachées à l’ancienne révision, comme prévu par le modèle actuel. |

## Vérification attendue

Comparer la même composition et la même fenêtre au mockup à 1920 × 1032 : les deux clips A/B doivent garder leur contenu et leur emplacement, mais adopter le contour neutre; l’action **Partager cette sélection · 2** doit rester visible et activée. Après réactivation du mode, les deux cibles doivent retrouver leurs marques. Vérifier séparément que clic, lecture temporelle, déplacement/rognage et commandes de piste reprennent leur sens normal lorsque le mode est coupé.

État de preuve initial : capture baseline live et status vérifiés avant code; maquette déterministe relue.

## Implémentation — 2 novembre 2026

Le code masque les repères propres au partage quand `TimelineShareSelection::enabled()` est faux, sans filtrer les clips de la timeline. Les cibles restent mémorisées; l’action de partage affiche leur nombre dans l’Inspecteur et dans l’en-tête compact. Une sélection de clip indépendante faite par l’édition normale peut garder son contour habituel.

Le build diagnostique final `81646ecc937e414843bac021dd5dbcba76d330b9b30a8b65750d2ba50f95b553` compile avec succès (SHA-256 exécutable `ca7792f38c081271ea0fddc3f13324856c0c1a5b18d1e66929e6d89d56e1a566`). Le bundle n’a pas été activé. `implementation-before-share-count.png` est une capture native d’un build intermédiaire : elle confirme la disparition des badges/contours de partage et le maintien des clips, mais elle précède le libellé numéroté de l’Inspecteur. Sa fixture synthétique comporte trois entrées et conserve une sélection éditoriale normale sur le titre.

La capture du build final a échoué avec « Aucune capture framebuffer native reçue dans le délai », y compris après augmentation du délai de démarrage. Cette capture et l’interaction réelle à la souris restent à qualifier. Aucun test automatisé n’a été lancé. La fenêtre de montage live n’a pas été relancée pour conserver ses cibles temporaires; elle ne charge donc pas encore le nouveau build.
