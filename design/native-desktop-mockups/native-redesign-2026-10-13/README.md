# Refonte ciblée des interfaces natives — 13 octobre 2026

Cette reprise termine une tranche restée incomplète dans **refonte-2026-10-08** et tient compte du logiciel observé le 13 octobre. Elle ne remplace pas les explorations précédentes : les captures, propositions et décisions de 2026-10-08 restent archivées.

## Périmètre

- **Illustration — Vectoriser une illustration**
- **Paramètres et informations**
- **Nouvelle production** — catalogue de recettes et brief; le même nouveau rail d’étapes encadre aussi les vues Plan et Revue humaine.

La coque native réellement observée (menus, onglets, rail d’icônes, sélecteur Atelier natif et commandes du panneau partagé) reste la coque courante. Le contenu métier React /tools, les autres modules, le Studio de montage et HyperFrames Studio ne sont pas redessinés ici.

## Maquettes

| Vue | Proposition |
|---|---|
| Vectorize, état sans projet lié | [Atelier plein cadre et configuration sous l’aperçu](proposed/vectorize-workbench-projectless.png) |
| Paramètres, aucun projet actif | [Registre de préférences en lignes pleine largeur](proposed/settings-control-table.png) |
| Production, étape Profil | [Fiche sélectionnée et catalogue tabulaire](proposed/production-recipes-table-projectless.png) |
| Production, étape Brief et sources | [Formulaire séquentiel projectless avec garde visible](proposed/production-brief-projectless.png) |

Les quatre images ont été composées de façon déterministe avec Segoe UI et les libellés source exacts. Elles sont des propositions, pas des captures de l’application. Le script reproductible est [render_mockups.py](render_mockups.py); les correspondances de contenu et les états non observés sont décrits dans [implementation-spec.md](implementation-spec.md).

## Comparaison avant refonte

Captures natives du build diagnostique correspondant à l’arbre courant avant modification :

- [Vectoriser une illustration — projectless](baseline/vectorize-current.png)
- [Paramètres et informations — projectless](baseline/settings-current.png)
- [Nouvelle production — Profil](baseline/production-current.png)
- [Nouvelle production — Brief et sources](baseline/production-brief-current.png)

Le binaire diagnostique avait le SHA-256 c3f63675543cb0722bebd6d851d1332a9f48124a73ec5d1bd26f5873679ee99c. Il a utilisé un profil Desktop isolé sous %TEMP%, sans registre de projet, média réel, plan, décision humaine, rendu ni écriture CapCut. La comparaison source/capture est dans la section « État initial et correspondance » du spécimen.

L’état initial confirmait la limite relevée par l’utilisateur : Vectorize en trois colonnes Ressources/Aperçu/Inspecteur, Paramètres en deux colonnes de cartes, et Production avec quatre boutons d’étape horizontaux et une galerie de profils en cartes. Les propositions remplacent ces trois architectures par un atelier centré sur son canevas, une table de réglages à largeur complète et un parcours de production à rail vertical avec un catalogue en lignes.

## Intégration et validation visuelle

Les trois compositions sont implémentées dans leurs modules natifs, sans modifier la coque :

- [vectorize_ui.rs](../../../native/track-content-desktop/src/app/vectorize_ui.rs) place le sélecteur de ressources au-dessus d’un canevas plein cadre, puis les réglages et les actions natives en dessous.
- [workspace_screens_ui.rs](../../../native/track-content-desktop/src/app/workspace_screens_ui.rs) rassemble les préférences en lignes pleine largeur et conserve le réglage récent de restauration des onglets du Navigateur.
- [production_ui.rs](../../../native/track-content-desktop/src/app/production_ui.rs) adopte un rail latéral sur grand écran, un rail repliable en largeur réduite, un catalogue en tableau et un brief séquentiel. Le même rail encadre Plan et Revue.

Captures natives du build final, profil temporaire isolé et registre projectless, sans action métier déclenchée :

| Vue | Fenêtre 1600 × 1000 | Fenêtre 980 × 680 |
|---|---|---|
| Vectorize | [capture post-build](post-build-verified-2026-10-13/vectorize-post.png) | [capture réduite](post-build-responsive-verified-980x680/vectorize-post-980x680.png) |
| Paramètres | [capture post-build](post-build-verified-2026-10-13/settings-post.png) | [capture réduite](post-build-responsive-verified-980x680/settings-post-980x680.png) |
| Production — Profil | [capture post-build](post-build-verified-2026-10-13/production-post.png) | [capture réduite](post-build-responsive-verified-980x680/production-post-980x680.png) |
| Production — Brief | [capture post-build](post-build-verified-2026-10-13/production-brief-post.png) | [capture réduite](post-build-responsive-verified-980x680/production-brief-post-980x680.png) |

Le build diagnostique final a réussi avec le SHA-256 `e39c602cd4f29c87888268f8d87baaa74214ca9bc2fd6514fdbfadf5613b1cdb`. Les images confirment les libellés projectless, la sélection désactivée sans contexte, les neuf recettes et les trois blocages du brief. Elles ne valident pas les états à sources chargées, les opérations en cours, un plan réel, une décision humaine ou le thème sombre; aucune donnée synthétique n’a été créée pour les simuler. Aucun test n’a été ajouté ou exécuté.

La capture 980 × 680 montre le rail de production replié en deux rangées (trois étapes puis une) et les réglages toujours étiquetés. Les contenus plus longs continuent sous le bord inférieur de la fenêtre. Le build reproduit aussi l’onglet « Nouvelle production (2) » visible avant la refonte; cette particularité de la coque est hors périmètre.
