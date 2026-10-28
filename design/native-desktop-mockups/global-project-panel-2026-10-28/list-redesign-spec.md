# Refonte de la liste des projets

## Tâche et problème observé

Depuis **Studio de montage**, retrouver un projet par son numéro ou son titre, puis le sélectionner. Le titre du projet actif reste visible dans la barre commune après le choix.

La capture utilisateur et `capture-diagnostic-1280x820.png` montrent la même liste : les boutons ont une hauteur fixe de 58 points, leurs identifiants et titres sont centrés, et le projet courant Mirinda n’apparaît pas dans la portion initiale visible. Le code de `active_project_sidebar` confirme ces éléments : deux lignes dans `Button::selectable`, `wrap()`, une taille exacte de 58 points et une marge de 3 points. Le format de liste donne beaucoup d’espace à chaque projet sans axe de lecture commun.

La capture historique du panneau et la capture utilisateur placent le bouton Projets dans la rangée blanche. Le code local contient déjà une modification séparée qui le déplace dans la barre de titre noire. Cette différence préexistante n’appartient pas à la refonte de la liste; la présente maquette ne propose aucun changement à l’en-tête.

## Proposition

- Garder le panneau à **260 points egui**, son fond et ses couleurs issues du thème natif courant. Ne pas réduire davantage la largeur du Studio.
- Aligner le titre, la recherche et les éléments de liste sur le même axe gauche.
- Mettre **PROJETS** et le compte courant (**12 projets** dans l’exemple) sur une seule ligne. Le compte change toujours selon le filtre.
- Garder le texte de recherche exact (**Rechercher par numéro ou titre…**), avec une loupe décorative dans le champ.
- Remplacer les blocs centrés de 58 points par des lignes sélectionnables de 48 points minimum, avec l’identifiant en petit monospace au-dessus du titre, un titre plus visible et un espacement régulier de 3 points. Les titres qui ne tiennent pas reviennent à la ligne et agrandissent seulement leur propre ligne.
- Garder le titre complet visible dans la liste; l’info-bulle expose aussi le titre intégral et l’identifiant `project_id` complet.
- Garder l’ordre du registre. Utiliser le fond de sélection et le contour du thème, avec un petit repère latéral, pour distinguer le projet actif sans dépendre uniquement de la couleur.

À 1280 × 820, le contenu actuel de l’exemple tient en une vue, y compris le projet actif `00000012`. La maquette conserve les vrais libellés lisibles dans les captures. `00000013` garde la portion de titre montrée par la source visuelle; aucun titre complet n’est inventé.

## Correspondance des contrôles

| Élément | Présentation proposée | Comportement conservé |
|---|---|---|
| **PROJETS** | Titre aligné à gauche | Titre de section |
| Compte | Petit badge à droite du titre | Même compte de projets ou de résultats filtrés |
| Recherche | Champ bordé avec loupe non interactive | Même saisie et filtrage par `folder_id` ou titre |
| Résultat | ID monospace puis titre complet, alignés à gauche; le titre revient à la ligne si nécessaire | Même ordre, même cible cliquable et même sélection clavier du bouton egui |
| Résultat actif | Fond et contour de sélection du thème, plus filet gauche | Même comparaison avec `active_project_id` |
| Info-bulle | Titre intégral et `project_id` | Texte intégral accessible au survol |
| Liste vide | Texte actuel « Aucun projet trouvé » | Inchangé |

Le clic conserve `try_activate_project_identity`, la synchronisation du projet et l’effacement de la recherche après sélection. Quand le champ a le focus, **Entrée** sélectionne aussi le premier résultat filtré, comme dans l’ancien sélecteur. Les projets archivés restent masqués. Aucun tri, groupe ou état métier supplémentaire n’est ajouté.

## Tokens et limites

Les fonds, bordures, textes, survols et sélection viennent de `ui_theme::configure` et des `visuals` egui. La maquette représente le thème clair observé; l’implémentation doit utiliser les mêmes rôles egui pour rester cohérente avec le thème sombre. La police est celle déjà chargée par egui; l’identifiant emploie la famille monospace existante.

La largeur de panneau reste fixe. La maquette et la capture cible sont à 1280 × 820; les très petites hauteurs, le redimensionnement étroit et les changements de DPI restent à qualifier. La scrollbar verticale garde la liste atteignable si des titres ou paramètres rendent le contenu plus haut.

## Revue de la maquette

`list-redesign-proposal.png` a été composé de façon déterministe sur `capture-diagnostic-1280x820.png`. Les 12 IDs et titres visibles sont dans leur ordre source; le compte et l’espace de recherche restent les mêmes. Le projet `00000012` utilise l’état sélectionné déjà défini dans le code. La loupe est un repère visuel; le titre incomplet du dernier projet garde l’ellipse de la source visuelle. Dans l’implémentation, les titres trop longs se replient et l’info-bulle fournit le titre et l’identifiant complets.

La capture diagnostique post-build `list-redesign-final-bundle-diagnostic-1280x820.png` montre le composant rendu avec le thème sombre et trois projets synthétiques du fixture `editing-studio-project-picker`; les IDs et titres sont visibles et la sélection active est lisible. Une capture précédente avait révélé que `Button::truncate()` masquait la seconde ligne du titre. Elle est conservée comme trace du défaut corrigé dans `list-redesign-post-build-diagnostic-1280x820.png`; les lignes utilisent désormais un bouton enveloppant dont la hauteur s’adapte au titre. La validation Entrée du premier résultat filtré est également implémentée, mais pas exercée dans le snapshot. La capture post-build valide le rendu du composant, pas les 12 projets du registre réel ni ses interactions. Les 12 lignes à 1280 × 820 ne sont représentées que dans la maquette déterministe.

La comparaison couvre la présentation et le contenu dessinés. Elle ne valide ni le clic, ni le focus clavier, ni le comportement réel de l’info-bulle, ni le rendu aux tailles étroites. Aucun mouvement n’est proposé.

## Audit live final du panneau — 28 octobre 2026

La [capture de l’application](live-audit-2026-10-28/project-list-after-final-bundle-1280x820.png) est issue du bundle standard `605ddf26405899eca847abbdca335dc7585278bcc363d8729a2a22a2dfc4d6fb`, exécutable SHA-256 `1bf832a8c5e8b3a4d16b8a47b2505c7c788c23e2a85f3e280c82ccd2d138ffd8`. Le PNG fait 1280 × 820 pixels à 1 pixel par point; son SHA-256 est `790d73e5d2c9b2b34c05ff079886ed62327ecf4ce3a5c4a59a0ccac86f4ae04e`.

L’audit visuel a détecté que `.frame(true)` seul ne dessinait pas les cartes inactives de `Button::selectable(false)`. L’appel `.frame_when_inactive(true)` corrige ce défaut. Dans la capture, les cadres et la sélection active sont visibles, les 12 projets actifs restent dans l’ordre canonique et `00000013` tient entièrement dans la liste; `00000012` est sélectionné.

L’application a été lancée dans un profil temporaire isolé. Le registre `project/` a été lu sans écriture; la base SQLite réelle a été ouverte en lecture seule, puis ses seules lignes d’identité ont été copiées vers la base temporaire pour rendre le projet actif disponible au Studio. L’application peut exécuter sa synchronisation automatique au démarrage dans ce profil; aucune commande de synchronisation n’a été lancée manuellement. Le dock droit est masqué dans cette capture compacte. La base temporaire ne contient aucun montage, donc la zone de travail centrale est vide. Le filtre et le clic sur une ligne n’ont pas été exercés; la validation clavier Entrée reste vérifiée dans le code, pas par cette capture. Aucun test automatisé n’a été lancé.
