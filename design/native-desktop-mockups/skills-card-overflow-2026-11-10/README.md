# Actions des cartes Skills — menu vertical ⋮ — 10 novembre 2026

## Demande et parcours

Depuis **Studio de montage → Texte & audio → Skills**, l’utilisateur consulte les propositions et peut copier celle qu’il veut demander à l’agent. Il a demandé que les quatre contrôles encadrés en rouge dans la capture soient regroupés derrière un bouton **⋮** vertical, puis affichés sous forme de liste claire à l’ouverture. Le bouton **Copier** reste visible : il n’était pas encadré.

## Éléments de référence

- [`capture-utilisateur.png`](./capture-utilisateur.png) est l’image fournie avec la demande, 515 × 532 px. Les trois cartes et leurs contrôles correspondent au composant `render_skill_card_content` de [`editing_studio_skills_ui.rs`](../../../native/track-content-desktop/src/app/editing_studio_skills_ui.rs#L1660). La capture ne contient pas d’empreinte de build; cette correspondance est confirmée par le code, mais son bundle d’origine n’est pas identifié.
- Le renderer commun affiche les cartes **Texte & motion design**, **Montage vidéo** et **Audio & voix**. Dans la capture, la rangée actuelle se lit `📋 Copier`, `📄 Fiche`, `ℹ Informations`, `✎ Modifier`, `🗑 Suppression`. Le bouton d’information affiche au survol le nom, la catégorie, le résumé, le contexte d’utilisation et l’origine du skill. Les actions des trois autres boutons sont transmises aux wrappers de carte, qui ouvrent le guide, le formulaire d’édition ou le gestionnaire de suppression.
- [`baseline-current-build/editing-studio-montage-video.png`](./baseline-current-build/editing-studio-montage-video.png) est une capture diagnostique du binaire `gui-diagnostics` recompilé le 10 novembre avec une composition synthétique. Elle confirme le shell et l’onglet **Skills** dans **Montage vidéo**, mais cet état ne rend pas les cartes de la vue **Texte & audio**. Elle ne remplace donc pas la capture utilisateur pour la comparaison des contrôles ciblés.
- [`postbuild-review-2026-11-11/editing-studio-montage-video.png`](./postbuild-review-2026-11-11/editing-studio-montage-video.png) montre les cartes du renderer partagé dans **Montage vidéo**, à 1920 × 1028 points, sur une composition synthétique. La capture du build précédent à la correction a révélé que le caractère `⋮` était absent de la police et apparaissait comme un carré vide. Le menu est fermé dans cette image; elle ne prouve pas l’ouverture ni l’action des commandes.

## Proposition

![Maquette déterministe du menu Skills ouvert](./mockup-menu-ouvert.png)

La maquette est rendue par [`render-mockup.mjs`](./render-mockup.mjs) à partir des libellés visibles dans la capture et des commandes déclarées dans le code. Elle montre le menu de la carte **Titre cinématique** ouvert. Le bouton de copie reste direct; le bouton **⋮** remplace les quatre contrôles encadrés.

À l’ouverture, le menu affiche immédiatement les commandes dans l’ordre de la rangée actuelle, avec une séparation avant la suppression :

- **📄 Consulter la fiche technique (.md)** ouvre le guide; lorsqu’il est déjà visible, le libellé devient **Masquer la fiche technique (.md)**.
- **ℹ Informations** développe dans le menu les mêmes détails qui apparaissaient auparavant au survol.
- **✎ Modifier ce skill** conserve l’état désactivé si le catalogue n’a pas pu charger.
- **🗑 Gérer la suppression** ouvre le gestionnaire existant et garde sa confirmation de suppression définitive; une séparation le distingue des autres commandes.

Les entrées sont propres à chaque carte et suivent son contexte. Le menu reste un seul niveau; l’entrée d’information se déplie sur place. Les actions sélectionnées ferment le menu et déclenchent les mêmes booléens et wrappers qu’auparavant. Aucun état métier ni stockage ne change.

## Évaluation de la maquette

La composition reprend l’onglet, le bandeau, l’avertissement de cible et les trois cartes visibles dans la capture utilisateur. Les contrôles condensés restent dans la rangée de chaque carte; l’action principale **Copier** reste reconnaissable. Le menu s’ouvre sous la carte et utilise l’espace libre sous les cartes dans cet état. Les actions secondaires ont un nom visible au lieu d’une icône seule.

L’image est une proposition déterministe, pas une capture de l’application. La comparaison pré-code a vérifié chaque action contre le renderer partagé et ses wrappers; l’identité du build de la capture utilisateur n’est pas disponible. L’audit a corrigé trois défauts : la fermeture au clic sur **Informations**, l’infobulle masquée de **Modifier** quand la commande est désactivée, et le glyphe `⋮` rendu en carré vide. Les trois points sont maintenant dessinés par egui; les boutons **⋮** et **Copier** ont un nom accessible. Le build diagnostique avec les deux premières corrections réussissait et a généré la capture citée ci-dessus. Le dernier rebuild après le dessin vectoriel s’arrête sur des incohérences de types dans `src/app/comparison_ui.rs`, un fichier modifié en parallèle. Le compilateur n’a signalé aucune erreur dans le renderer Skills, mais le binaire actuel n’a pas été produit; la capture précédente ne valide donc pas le dernier dessin. `agent-control status` ne trouve aucune session live; l’ouverture du menu, le clavier et l’ordre de focus restent à vérifier dans une fenêtre native.
