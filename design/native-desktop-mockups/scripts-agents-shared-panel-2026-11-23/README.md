# Panneau partagé « Scripts agents » — 23 novembre 2026

## Demande et tâche

Dans le dock commun à droite, retrouver une action, vérifier ses paramètres, demander son précontrôle, confirmer si nécessaire et suivre son résultat. La demande porte sur la hiérarchie du panneau et la cohérence de son thème avec l’écran qui l’entoure.

## Comparaison au code et aux captures

- Les deux captures fournies montrent le même panneau étroit : quatre étapes, une recherche, un filtre Famille, le catalogue puis la fiche de l’action sélectionnée. Dans la capture du Studio, le fond du dock est sombre mais les cartes et leurs contrôles restent clairs. Dans Paramètres, le contenu principal et le panneau sont clairs.
- Le snapshot Desktop courant du 23 novembre (`agent-snapshots/dcccfe84532556c0dd66b0f15eaf18842780d7932b7af374b222f8e13f541644.png`, 1920 × 1028, 1 pixel par point) confirme la structure et le mélange de thèmes. Il porte sur **Frame sélectionnée**, projet **Maison dans la forêt**; la capture utilisateur de référence porte sur Montage vidéo et **Code & Artefacts**. Seul le dock commun est comparé ici; le reste de ces vues est hors périmètre.
- Le code place les quatre boutons dans `script_ui.rs::render_script_stepper`, puis empile la recherche, le filtre, une liste défilante de 220 points et la fiche de l’action dans `work_panel_scripts_contents`. La fiche garde paramètres, métadonnées, résultats prévus et bouton de précontrôle.
- Dans `work_panel_ui.rs`, le dock du Studio prend `STUDIO_CANVAS`, mais la branche `RightPanelTab::Output` ne transmet pas le style Studio au contenu **Scripts agents**. `ui_theme::workspace_panel` choisit ensuite sa surface depuis les visuels reçus. Ce contraste explique les cartes claires de la capture sombre.

## Maquettes pré-code

Les deux propositions utilisent les contrôles et données visibles dans les captures; elles ne constituent pas une preuve du fonctionnement interactif.

| État | Maquette |
| --- | --- |
| Studio sombre | [proposition-sombre-studio.png](proposition-sombre-studio.png) |
| Écran clair | [proposition-claire-parametres.png](proposition-claire-parametres.png) |

Sources conservées : [capture utilisateur sombre](baseline-dark-studio-user.png) et [capture utilisateur claire](baseline-light-settings-user.png). Le rendu déterministe est reproductible avec `node render-mockups.mjs`.

## Décisions de présentation

- Garder la navigation Catalogue / Précontrôle / Confirmation / Résultats au même endroit, avec une rangée plus compacte et une étape active évidente.
- Ne montrer qu’un seul titre **Scripts agents** : le titre du panneau commun suffit; le grand titre intérieur est redondant.
- Donner toute la largeur utile au champ de recherche, conserver **Actualiser**, puis aligner Famille et le compte des résultats.
- Garder le catalogue et la fiche sélectionnée l’un sous l’autre. Une double colonne serait trop étroite pour les paramètres dans le dock d’environ 490 points.
- Distinguer la liste et la fiche avec des surfaces sobres, des bordures discrètes et une marge constante. Laisser la fiche se réduire à son contenu lorsqu’elle est courte et défiler lorsqu’elle dépasse la hauteur disponible.
- Appliquer les visuels du Studio au contenu Scripts quand le dock apparaît dans le Studio. Ailleurs, conserver le thème global Clair / Sombre / Auto.

Les boutons gardent leurs conditions d’activation, le changement d’étape garde sa logique d’approbation, le catalogue conserve recherche et filtre, et le précontrôle garde ses paramètres, ses résultats et son action. Aucune opération de script n’a été lancée pour créer ces captures.

## État

Le code natif a été modifié puis examiné sur deux captures post-build. Le changement conserve les étapes, le catalogue, le détail sélectionné et les commandes métier; il améliore l’alignement et applique le thème de l’écran au dock.

## Captures après compilation

| État | Capture 1920 × 1028 |
| --- | --- |
| Studio sombre | [editing-studio-scripts-agents.png](implementation-captures-post-build/studio-dark/editing-studio-scripts-agents.png) |
| Paramètres clair | [settings-scripts-agents.png](implementation-captures-post-build/settings-light/settings-scripts-agents.png) |

Les deux captures proviennent du bundle diagnostique `8f7def160f6cac118ed780c39555b08e4491079a2fdb962e074bb519d294129b` (SHA-256 exécutable `a3bf00cc6fa8ec692d72fc6616bef97f241c815c3a4b728629864c5dd0c4ad3a`) et de profils temporaires séparés. Inspection terminée : dans le Studio, le fond, les cartes et les contrôles du dock sont sombres; dans Paramètres, les deux surfaces sont claires. Le titre intérieur redondant a disparu, la recherche prend la largeur utile et la fiche se limite à son contenu visible.

Il s’agit d’une fixture synthétique sans média ni vrai brouillon. Les manifestes confirment `fixtureRevisionUnchanged: true`; aucune action de catalogue, précontrôle ou confirmation n’a été exécutée. Le paquet n’a pas été activé.
