# Projet actif et bouton « + » dans la barre commune — 21 octobre 2026

## Demande

Les captures annotées demandent d’afficher après **Espace** la sélection de projets présentée dans le Studio de montage, puis de placer le bouton **+** immédiatement après cette sélection. Les flèches et le texte visibles dans l’interface sont des repères visuels, pas des consignes supplémentaires.

## Références et comparaison de départ

- [Accueil agents fourni](baseline-user-agents.png) : **Espace** est à gauche; le bouton **+** est à l’extrémité droite de la barre d’onglets.
- [Studio de montage fourni](baseline-user-studio.png) : la deuxième rangée est la même; le sélecteur **Projet actif** se trouve actuellement dans l’en-tête Studio et affiche **Une minute pour commencer**.
- L’inventaire Rust associe `primary_section_selector` et le menu **+** à `app/shell_ui.rs::top_toolbar`; le sélecteur Studio est `editing_studio_project_picker` dans `app/editing_studio_ui.rs`. `app/project_state.rs::try_activate_project_identity` gère déjà le changement d’identité et synchronise le `projectId` du Studio.
- Les captures sont les preuves visuelles utilisateur les plus récentes; leur build exact n’est pas identifié. L’inventaire du code confirme les contrôles et les actions existants, sans prouver que le processus ouvert utilise exactement ce checkout.

## Proposition pré-code

[Maquette déterministe de la rangée supérieure](mockup.png) · [spécification des contrôles et états](implementation-spec.md)

La maquette garde la barre de titre et les onglets existants, insère le projet actif après **Espace**, déplace le même **+** après le projet, puis laisse les onglets suivre. La sélection commune reprend le flux `try_activate_project_identity`; le sélecteur redondant dans l’en-tête du Studio est retiré pour garder une seule source de choix.

## Revue de la maquette

Comparée aux captures fournies et au code courant : les libellés existants sont conservés; la valeur du projet est reprise de la capture Studio; le menu **+** n’est ni cloné ni amputé; seuls l’emplacement du sélecteur et celui du **+** changent. Les captures post-implémentation ci-dessous vérifient la largeur et le menu ouvert à 1920 × 1028.

## Implémentation

Sur Windows, le sélecteur global apparaît juste après **Espace**, puis le **+** et les onglets. Il utilise le registre des projets et le flux existant `try_activate_project_identity`; le sélecteur du Studio est retiré pour éviter un second contrôle. Les autres plateformes conservent le sélecteur local du Studio.

Le module partagé est [project_selector_ui.rs](../../../native/track-content-desktop/src/app/project_selector_ui.rs). Le rendu de la rangée est dans [shell_ui.rs](../../../native/track-content-desktop/src/app/shell_ui.rs), et l’intégration Studio dans [editing_studio_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_ui.rs).

## Vérification post-build

`cargo check --locked --offline --jobs 1 --bin track-content-desktop` et `cargo build --locked --offline --jobs 1 --features gui-diagnostics --bin track-content-desktop` passent.

- [Studio sans menu, 1920 × 1028](post-build/studio-closed-synthetic-1920x1028.png) : montre le projet synthétique actif, l’ordre **Espace → projet → + → onglets** et l’absence du contrôle local dans Studio.
- [Sélecteur ouvert, 1920 × 1028](post-build/project-picker-open-synthetic-1920x1028.png) : montre les trois lignes synthétiques, dont le projet actif, après **Espace** et le **+** juste après.
- [Sélecteur ouvert, 980 × 680](post-build/project-picker-open-synthetic-980x680.png) : confirme que le projet et le **+** restent visibles à la largeur minimale du diagnostic et que l’onglet Studio reste accessible.

Un premier snapshot avait repris le registre du profil diagnostic et affiché ses noms dans la liste. Le diagnostic a été corrigé pour invalider le rafraîchissement initial en cours; les captures précédentes, contenant ces noms, ont été supprimées. Les nouvelles images affichent uniquement les trois lignes synthétiques. La prévisualisation Studio reste vide parce que `gui-fixture` n’existe pas dans le registre canonique actif; les captures valident la disposition et l’ouverture du menu, pas un changement de projet réel. Le build émet des avertissements préexistants dans d’autres modules. Aucun test n’a été lancé.
