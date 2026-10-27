# Fiche d’implémentation — sélecteur global de projet

Date : 27 octobre 2026. Surface : shell natif Rust/egui, menu global en haut de fenêtre. La capture utilisateur montre **Studio de montage**; le même composant sert aussi aux barres globales de **Navigateur** et **Outils web**.

## Demande

Afficher le numéro de dossier de chaque projet, par exemple `00000013`, et ajouter un champ de recherche au sélecteur global. Le besoin est visible sur la capture fournie : le menu ne montrait que les titres et il fallait parcourir la liste manuellement.

## Contrat livré

- Le déclencheur fermé garde le titre du projet actif et sa largeur de 270 points.
- Le menu ouvert mesure au moins 460 points de large et 320 de haut. Il contient un champ **« Rechercher par numéro ou titre… »**, le nombre de projets ou résultats et la liste.
- Chaque ligne affiche `folder_id` avec ses zéros initiaux, suivi du titre. Le projet actif reste surligné; l’ordre du registre est conservé et les projets archivés sont exclus.
- La recherche filtre immédiatement les sous-chaînes sans distinction de casse dans le numéro ou le titre. La liste défile indépendamment du champ et conserve une hauteur minimale de 185 points pour rester visible dans les fenêtres compactes.
- À l’ouverture, le champ reçoit le focus. Entrée sélectionne le premier résultat, clic sélectionne une ligne, Échap ou un clic extérieur ferme le menu. La requête est effacée à la fermeture.
- Une recherche vide affiche **« Aucun projet trouvé »**.
- La sélection continue d’utiliser `project_id`; `folder_id` sert à l’affichage et à la recherche. Le sélecteur n’ajoute aucune donnée persistée.

## Registre et identités

`ProjectRegistryProjection.folder_id` est une chaîne et conserve les zéros initiaux. Le registre synchronisé contenait 13 identités, dont 12 projets actifs et un archivé lors de l’audit `pnpm run project:registry-audit`. `00000012` est **Expérience avec une bouteille Mirinda**; `00000013` est **Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi**. Leur `project_id` opaque demeure la clé de sélection.

## Captures et vérification manuelle

- Les captures [avant](baseline-live-open-2026-10-27.png) et [maquettes](proposal-open-2026-10-27.png) documentent l’état de départ et la proposition.
- La capture [après — liste ouverte à 1280 × 820](post-build-live-open-1280x820.png) montre le champ de recherche, 12 projets et cinq lignes visibles. Le panneau latéral droit était masqué pour laisser plus de place au menu.
- La capture [après — recherche de `00000013`](post-build-live-search-00000013-1280x820.png) montre un résultat : le projet de Pompéi. Aucun projet n’a été sélectionné pendant cette vérification; Mirinda est resté actif.
- Une recherche par fragment de titre, un état sans résultat et la fermeture Échap ont aussi été vérifiés en direct. La fermeture efface la requête. Les interactions Échap et recherche n’ont pas modifié le projet ni ses données.
- Le composant est raccordé aux trois barres partagées. La vérification visuelle a été faite dans **Studio de montage** seulement; les présentations dans **Navigateur** et **Outils web** restent à qualifier.

## Build et limites

`rustfmt --check` et `git diff --check` passent. `cargo check --locked --offline --jobs 2` a réussi avec l’interface de recherche avant le correctif de hauteur minimale; `cargo build --locked --offline --jobs 2` a ensuite réussi avec ce correctif, avec 53 avertissements déjà présents. Aucun test automatisé n’a été lancé.

Après ces captures, une garde supplémentaire a été ajoutée au raccourci global Ctrl+J afin qu’il ne masque pas le panneau latéral pendant que le sélecteur est ouvert. La recompilation de cette dernière ligne est bloquée par sept erreurs `E0594` dans `src/app/editing_studio_editor_ui.rs` (mutations sur un style partagé via `Arc`), fichier modifié parallèlement et non touché ici. Le build et les captures réussis précèdent cette garde clavier; la nouvelle garde n’est donc pas encore compilée.

Le comportement visuel en largeur compacte, les autres emplacements du composant et la sélection au clavier par Entrée ne sont pas qualifiés en capture. La sélection par Entrée n’a pas été déclenchée en direct afin de garder le projet actif inchangé.
