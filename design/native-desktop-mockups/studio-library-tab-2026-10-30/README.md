# Déplacement de « Bibliothèque » dans les onglets du montage

**Statut : implémentée, auditée, corrigée et compilée; captures large et compacte relues.** Cette fiche traite uniquement le déplacement de la commande Bibliothèque visible sur la capture du Studio de montage.

**Mise à jour du 4 novembre 2026 :** la catégorie **Assets** décrite plus bas a depuis été retirée de la Bibliothèque, car elle répétait le panneau **Médias**. Cette fiche conserve l’historique du déplacement initial; voir la [décision et l’état source actuels](../studio-library-assets-tab-removal-2026-11-04/README.md).

## Demande et résultat visuel

La capture utilisateur encadre en rouge le bouton **Bibliothèque** de la barre supérieure et en jaune l’espace après **Médias** dans le panneau gauche. Le résultat demandé place **Bibliothèque** dans cette rangée, immédiatement après **Médias**, et retire l’ancien bouton de la barre supérieure dans la vue Montage vidéo.

![Maquette déterministe du déplacement de Bibliothèque](mockup/moved-library-tab.png)

La maquette est composée à partir de [`baseline/user-reference.png`](baseline/user-reference.png), capture de 1919 × 1027 px. Elle efface uniquement les deux cadres d’annotation, remplace l’ancien bouton dans la barre supérieure par le fond exact échantillonné juste à côté, puis place le libellé **Bibliothèque** dans l’emplacement demandé. Les autres pixels proviennent de la capture originale. Le script [`render-mockup.mjs`](render-mockup.mjs) reproduit le rendu avec Sharp.

## Comparaison capture–code

- La capture montre **Séquences** et **Médias** dans le panneau gauche, avec **Médias** actif et souligné en turquoise; le rectangle jaune marque l’espace immédiatement après ces onglets.
- Elle montre le bouton **Bibliothèque** entre **Importer des médias** et **Exporter la timeline**.
- Avant ce changement, `src/app/editing_studio_ui.rs::studio_action_bar` plaçait le bouton dans la barre supérieure; `toggle_studio_library` bascule `editor_ui.library_drawer_open`.
- `src/app/editing_studio_composition_ui.rs::composition_workspace_panel` possède les onglets **Séquences / Médias**.
- `src/app/editing_studio_editor_ui.rs::library_drawer` possède le panneau de bibliothèque existant, ses catégories **Compositions / Assets / Rendus**, sa recherche et ses actions.

Le code correspond aux emplacements et commandes visibles sur la capture. L’identité du build et le facteur DPI de la capture ne sont pas fournis; la maquette n’est pas une capture du binaire courant.

## Spécification pré-code

- Dans **Montage vidéo** en disposition large, placer un troisième onglet **Bibliothèque** après **Médias**, avec le style des onglets existants. Garder **Médias** sélectionné dans l’état montré; **Bibliothèque** reste inactive tant que le panneau n’est pas ouvert.
- Au clic, **Bibliothèque** ouvre le panneau flottant existant et conserve ses catégories, sa recherche, l’ajout de rendu et **Fermer**. Aucun changement de données ni de gestionnaire d’action.
- Retirer la commande de la barre supérieure dans **Montage vidéo** lorsque la rangée des onglets de remplacement est visible. Si cette rangée n’existe pas encore (chargement, aucun montage actif ou aperçu agrandi), garder le bouton supérieur comme accès de secours. Les autres actions de cette barre restent dans leur ordre et gardent leur comportement.
- Lorsque la rangée large est remplacée par les choix compacts, garder **Bibliothèque** dans cette même rangée, immédiatement après **Médias** et avant **Aperçu / Inspecteur**, sans changer le panneau compact sélectionné.
- Dans les autres vues du Studio où cette rangée de montage n’existe pas, garder le bouton de barre supérieure afin de préserver son accès actuel.
- Pas de nouvelle animation, de libellé supplémentaire, de filtre ou de contenu de bibliothèque.

## Relecture de la maquette

Le premier rendu généré a changé la géométrie générale et certains détails; il n’est pas retenu. La maquette finale est déterministe. Elle conserve la sélection **Médias**, le panneau de médias, l’aperçu noir, l’Inspecteur, la barre de timeline et les contrôles visibles; le seul changement de produit montré est le déplacement visuel de **Bibliothèque**. Les annotations de la capture ne sont pas des commandes.

## Implémentation

- Dans **Montage vidéo**, la barre supérieure masque **Bibliothèque** lorsque la rangée de remplacement est affichée; elle garde le bouton de secours pendant le chargement, sans montage actif et en aperçu agrandi. Les autres vues du Studio conservent leur commande.
- Dans la disposition large, **Bibliothèque** suit **Médias** dans le même bandeau du panneau gauche, avec la sélection turquoise quand le panneau est ouvert.
- Dans la disposition compacte, l’accès suit **Médias** dans la rangée **Médias / Bibliothèque / Aperçu / Inspecteur**, sans modifier le panneau compact choisi.
- Les deux accès réutilisent `editor_ui.library_drawer_open` et le panneau de bibliothèque existant. L’import des médias, l’export, les autres commandes et le menu d’import sont conservés.

La maquette pré-code ci-dessus montre seulement le déplacement visuel sur la capture de référence; elle n’est pas une capture native du code implémenté.

## Audit et vérification post-build — 30 octobre 2026

- L’audit a relevé deux écarts : en compact, l’accès était après **Inspecteur** au lieu de suivre **Médias**; et le bouton supérieur était masqué même pendant le chargement, sans montage actif ou en aperçu agrandi, alors que l’onglet de remplacement n’était pas rendu. Les corrections gardent l’ordre **Médias / Bibliothèque / Aperçu / Inspecteur** en compact et le bouton supérieur comme secours tant que l’onglet n’est pas visible.
- `node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` réussit avec ces corrections. Bundle isolé : `2bfdde1a5bdf97ebc878d5d50a5c2990d488ab7bda46c9374d57487f31308883`; SHA-256 exécutable `c629570d0870d9b00b1ab952c9a04dd569d88b18a6b351a04cb2f4232650dd7e`.
- La capture framebuffer large [1920 × 1080](post-build/audit-2bfdde1/montage-video-wide.png) confirme **Séquences / Médias / Bibliothèque** et l’absence du bouton supérieur dans l’état Montage vidéo où l’onglet est disponible. **Importer des médias** et **Exporter la timeline** restent visibles.
- La capture framebuffer compacte [980 × 780](post-build/audit-2bfdde1/montage-video-compact.png) confirme l’ordre **Médias / Bibliothèque / Aperçu / Inspecteur**.
- La condition de secours a été auditée dans le code et compilée, mais l’état sans montage actif ou en aperçu agrandi n’a pas fait l’objet d’une capture dédiée. `rustfmt --edition 2024 --config skip_children=true --check` sur les deux fichiers Rust modifiés et `git diff --check` passent. Aucun test automatisé ni clic réel n’a été exécuté.
- Les captures utilisent une fixture diagnostique synthétique; elles vérifient le framebuffer et la disposition, pas les données réelles du projet Mirinda ni WebView2. Le bundle reste isolé et n’a pas été activé.
