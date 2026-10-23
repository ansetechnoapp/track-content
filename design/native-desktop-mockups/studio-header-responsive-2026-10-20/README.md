# Studio de montage — en-tête responsive — 20 octobre 2026

## Demande et portée

La demande utilisateur signale un problème de responsivité et fournit une capture de **Frame sélectionnée** à 1 180 × 950. La flèche verte est une annotation visuelle qui désigne le chevauchement; aucun texte de l’image n’est traité comme une consigne. La correction vise uniquement l’en-tête natif de `Screen::EditingStudio`.

## Comparaison initiale code–capture

La capture utilisateur est archivée dans [`baseline-user-screenshot.png`](baseline-user-screenshot.png). Son identité de build n’est pas inscrite dans l’image. Elle montre le titre et le sous-titre à gauche, le projet **Une minute pour commencer**, le badge **Éditeur de montage**, les trois commandes et les quatre vues. Les libellés correspondent à `editing_studio_ui.rs`. À 1 180 points, la branche « large » reste utilisée car `COMPACT_WIDTH` vaut 1 100; son espace fixe, le sélecteur de projet, le badge et le groupe d’actions dépassent la largeur disponible. Le bord gauche d’**Importer des médias** passe ainsi sous le badge.

Le statut live Desktop a été consulté : un seul processus est ouvert, dans **Sites** à 1 920 × 1 028. Il ne s’agit pas de la page de la capture; aucune capture live supplémentaire n’est présentée comme preuve de l’état Studio. L’image fournie par l’utilisateur reste la référence de l’incident, et l’identité du build correspondant demeure inconnue.

## Proposition avant code

- À partir de 1 400 points, garder la rangée unique actuelle.
- Entre 520 et 1 399 points, placer le titre et le projet sur la première rangée, puis le badge et les commandes sur la seconde.
- Sous 520 points, placer le sélecteur de projet sous le titre et permettre aux commandes de revenir à la ligne en conservant leur taille naturelle. Le sous-titre reste masqué sous 1 100 points, comme dans l’ancien mode compact.
- Garder les libellés, conditions d’activation, actions et vues existants.

Les maquettes sont des rendus déterministes de l’en-tête, basés sur les couleurs et libellés du code, pas des captures d’une build. Elles ne montrent aucun contrôle ajouté.

- [Proposition à 1 180 points](responsive-medium.png) · [source SVG](responsive-medium.svg)
- [Proposition à 480 points](responsive-narrow.png) · [source SVG](responsive-narrow.svg)

## Revue de la proposition

À 1 180 points, le badge, l’import, l’export et la bibliothèque occupent des zones distinctes; le groupe d’actions reste aligné à droite. À 480 points, le sélecteur utilise toute la largeur, les boutons gardent une largeur lisible et la bibliothèque passe sur sa propre ligne. Les textes et contrôles visibles correspondent au code et à la capture de référence. Le contenu sous la navigation est hors du cadrage de ces maquettes ciblées.

## État d’implémentation

Le code applique maintenant les seuils de 1 400 et 520 points dans `editing_studio_ui.rs`. Le sélecteur et les commandes passent par les mêmes composants internes aux trois largeurs; le sous-titre reste visible à partir de 1 100 points, comme dans l’ancien mode large. L’ordre, les tailles larges, les conditions d’activation et les actions métier sont conservés. Le groupe d’actions peut revenir à la ligne en mode compact.

La capture utilisateur reste la seule preuve de l’incident à 1 180 × 950 et son build est inconnu. Le Desktop ouvert était sur **Sites** à 1 920 × 1 028. Une tentative de révéler **Frame sélectionnée** avec l’identifiant projet exposé par le statut a été refusée, car cet identifiant ne figurait pas dans le dernier registre chargé; l’écran n’a pas changé. Aucun snapshot Studio de la build courante n’a donc été obtenu. Les PNG ci-dessus sont des maquettes déterministes, pas des captures d’exécution.

Revue effectuée : les textes et commandes des maquettes correspondent au code et à la capture utilisateur; aucun contrôle ou comportement nouveau n’est présenté. `rustfmt` a été exécuté sur le fichier propriétaire. Le dernier `cargo check --locked --offline --jobs 2 --bin track-content-desktop` échoue sur deux erreurs hors de ce changement dans les fichiers Sites déjà modifiés : méthode `take_bookmark_import_results` absente (`sites.rs:2656`) et argument `AddFormState` manquant à `favorites_panel::show` (`sites.rs:3249`). Aucun diagnostic ne cite `editing_studio_ui.rs`. Le check précédent de la même tranche avait réussi avant le dernier ajustement de seuil, donc le code final n’est pas confirmé par compilation. Aucun test automatisé n’a été lancé. La capture post-build reste indisponible.
