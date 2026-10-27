# Studio de montage — visibilité des vues — 27 octobre 2026

## État

Fonction implémentée dans le logiciel natif Rust/egui : un bouton checklist apparaît dans l’en-tête de `Studio de montage`, immédiatement avant **Importer des médias**. Il ouvre les quatre vues avec une case par vue. Le mode automatique masque une vue seulement après une lecture réussie sans contenu; les états inconnus, en chargement ou en erreur restent affichés. Un choix manuel permet de forcer l’affichage ou le masquage pour le projet courant, et **Rétablir les règles automatiques** enlève ces choix.

Le build final `c833c5f6f47dd09f351b01fa4331953eaf6cc316dc137815cd4635fa4e46b4a6` a été lancé dans le projet **Expérience avec une bouteille Mirinda**; son exécutable a le SHA-256 `56c920fe3c178bd0f97ccc1c125770f6c47bd06d958cac738ef258fb7edab133`. À 1920 × 1032, le menu présente les quatre vues avec **Montage vidéo** et **Timeline** visibles et les deux vues vides masquées automatiquement. La revue visuelle a conduit à éclaircir les textes et les cases, à augmenter leur taille et l’espacement; la seconde revue confirme leur lisibilité.

Le clic sur **Frame sélectionnée** a réellement ajouté cette vue à la navigation malgré l’absence de frames. **Rétablir les règles automatiques** l’a ensuite masquée de nouveau. La fenêtre finale reste ouverte sur le projet, en mode automatique. Les captures et leurs empreintes sont dans [`post-build/`](post-build/README.md) — voir aussi la capture du [menu automatique](post-build/manager-auto-1920x1032.png) et celle de la [vue Frame réactivée](post-build/frame-manually-enabled-1920x1032.png). Ces captures egui ne contiennent pas les pixels enfants du navigateur CEF.

## Références et comparaison code/capture

- `baseline/live-montage-1920x1032.png` est une capture native propre du projet **Expérience avec une bouteille Mirinda**, sur **Montage vidéo**, à 1920 × 1032 points, facteur 1. Le snapshot egui a le SHA-256 `295757ddf9fc407bc187698ac5acd78f936cab66434ace852255a7a6f0042f2b`.
- `baseline/live-frame-empty-1920x1032.png` est le même projet sur **Frame sélectionnée**. L’écran indique `0 frames`, tandis que l’onglet reste actuellement visible; le snapshot egui a le SHA-256 `de6ec2f41b9e9127f3bef692fb9b84b8ed3d0b8b46488196d471c094287eaa64`.
- Les deux captures viennent de la fenêtre native active `target/debug/track-content-desktop.exe` (SHA-256 `4AED72003C5A924DC88742A76DA286E3F98E80C0E26DCFD9728A8A0AD7A4517`). Le capture egui n’inclut pas les pixels enfants WebView2 du lecteur.
- La source correspond aux contrôles observés : `editing_studio_ui.rs` fournit titre, import, bibliothèque et export; `editing_studio_editor_ui.rs::render_view_navigation` affiche sans condition les quatre vues, avec **Frame sélectionnée** vide dans le second snapshot. La capture utilisateur annotée confirme le même emplacement et les quatre libellés; son build n’est pas identifié.

## Proposition d’interface

Placer dans la zone rouge un bouton carré à icône seule, immédiatement avant **Importer des médias**. L’icône native `StudioViews` représente trois lignes de cases à cocher. Son infobulle est **Gérer les vues du Studio**. Elle ouvre un menu aligné sous le bouton, de largeur approximative 320 points, intitulé **Vues du Studio**.

Le menu liste toujours les quatre vues, y compris celles masquées :

| Vue | Présence attendue dans la capture de proposition | État affiché |
|---|---|---|
| Montage vidéo | Médias et clips présents | Cochée — Automatique |
| Frame sélectionnée | Aucune frame de la planche | Décochée — masquée automatiquement |
| Lecteur vidéo | Aucun rendu avec version | Décochée — masqué automatiquement |
| Timeline | Clips présents | Cochée — Automatique |

Une case cochée ou décochée crée un choix explicite pour cette vue et ce `project_id` : **Toujours afficher** ou **Masquer**. Le pied de menu **Rétablir les règles automatiques** retire tous les choix explicites du projet. Sans choix explicite, les onglets suivent automatiquement le contenu du projet.

## Règles de contenu

Évaluer chaque vue dans l’un des états `Inconnu`, `Chargement`, `Erreur`, `Vide` ou `Présent`. En mode automatique, ne masquer qu’après une lecture réussie et vide pour le projet actif. Une vue inconnue, en chargement ou en erreur reste visible afin de ne pas confondre une donnée indisponible avec l’absence de contenu.

| Vue | Critère « présent » |
|---|---|
| **Montage vidéo** et **Timeline** | Au moins une composition du projet contient un asset importé ou un clip vidéo, image, texte ou audio. Les deux vues utilisent le même éditeur et la même composition; elles partagent donc ce critère. |
| **Frame sélectionnée** | La planche du projet contient une frame avec révision, ou une scène en préparation. Un fichier d’image indisponible ne suffit pas à cacher une révision utile au diagnostic. |
| **Lecteur vidéo** | Au moins un rendu du projet contient une `latest_version`. L’indexation ou la miniature ne détermine pas la présence. |

Le masquage automatique est suspendu pour la vue de composition pendant un chargement, une sauvegarde, des changements non enregistrés ou un import en cours. Si la vue active devient masquée après une sauvegarde ou un changement de contenu, sélectionner la première vue encore visible. Si aucune vue n’est visible, garder l’en-tête et son bouton accessibles et afficher un état expliquant que l’utilisateur doit réactiver une vue depuis **Gérer les vues**.

Les choix explicites sont indexés par `project_id` et gardés pendant la session Desktop. Ils ne modifient pas les données métier du projet. Ils ne sont pas conservés après la fermeture de Desktop.

## Revue de la maquette

`proposal/view-visibility-manager-1920x1032.png` reprend le snapshot live du montage et superpose le bouton et son menu avec le contraste renforcé après revue. Les quatre noms de vues correspondent au code courant; les statuts vides proviennent du projet de référence (0 frame et aucun rendu sélectionné). Les captures natives du build final sont dans [`post-build/`](post-build/README.md).

À qualifier après implémentation : popup au clavier et fermeture/restauration du focus, espace compact de l’en-tête, bascule entre projets, chargements/erreurs asynchrones, dernière vue masquée, et actualisation de la disponibilité après ajout/suppression d’un asset. La capture egui confirme le shell natif et la géométrie, pas la peinture WebView2.
