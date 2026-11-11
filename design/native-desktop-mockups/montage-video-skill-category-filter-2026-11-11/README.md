# Filtre discret des catégories Skills — Montage vidéo

## Demande et parcours

Dans **Studio de montage → Montage vidéo → Skills**, filtrer les techniques par catégorie sans afficher en permanence une rangée multi-ligne de noms déjà répétés sur les cartes. La catégorie garde son rôle de filtre et reste identifiable sur chaque carte.

## Éléments de référence

- [`capture-utilisateur.png`](./capture-utilisateur.png) est la capture fournie avec la demande, 515 × 532 px. Elle montre **Skills**, les sept catégories, leurs comptes et les cartes; aucune empreinte de build n’y figure.
- [`baseline-current-build-skills-confirmed/editing-studio-montage-video.png`](./baseline-current-build-skills-confirmed/editing-studio-montage-video.png) est une capture diagnostique du bundle courant, SHA-256 exécutable `d46f5e95d57850ef31b2ee01a3711f2ff585e6a46fc3a608d487104eb4cf38ad`, à 1920 × 1028 points. Elle montre le panneau **Skills** avec les mêmes catégories, comptes, cartes et actions; sa fixture synthétique a un clip texte sélectionné. La capture utilisateur montre le curseur sans sélection. La fenêtre live n’a pas été changée.
- Le comportement courant est déclaré dans `native/track-content-desktop/src/app/editing_studio_skills_ui.rs` : filtres déroulants simulés par une rangée `horizontal_wrapped`, badge de catégorie sur les cartes. La composition montre le panneau du Studio et le renderer commun des cartes.

## Proposition

![Filtre compact fermé](./category-filter-compact.png)

![Menu des catégories ouvert](./category-filter-open.png)

![Catégorie sélectionnée](./category-filter-selected.png)

Un seul contrôle **Catégorie · Toutes (7)** remplace la rangée permanente. Le menu garde **Toutes (7)**, les sept catégories et leurs comptes; **Sites** conserve son globe. Après sélection, le contrôle affiche la catégorie et le nombre de résultats. La sélection conserve le filtrage existant, et **Toutes** le réinitialise.

Sur les cartes de **Montage vidéo**, le nom de catégorie devient une petite métadonnée grise sans fond. Le titre de la technique reste l’information la plus visible. Les autres catalogues conservent leur badge actuel.

Le compromis est explicite : les catégories détaillées sont visibles à l’ouverture du contrôle. Le libellé permanent **Catégorie** garde le filtre repérable.

## Revue de fidélité et limites

Les trois rendus sont des propositions SVG déterministes, établies à partir des libellés des sept fichiers JSON vidéo. Les titres, catégories et comptes correspondent à la capture utilisateur et au catalogue courant. Le crop de maquette suit la capture 515 × 532; l’inventaire du shell complet reste visible dans la capture diagnostique séparée.

La première capture synthétique du build courant ouvrait par défaut **Séquences**. Le point d’entrée `TRACK_GUI_STUDIO_SKILLS_FIXTURE=1` a permis de rendre **Skills** sur le même binaire sans piloter la fenêtre. Une capture suivante du panneau confirme les éléments comparés ci-dessus. Le ciblage par clip diffère entre la fixture et la capture utilisateur, sans incidence sur le filtre.

Le menu ouvert et l’état filtré sont des propositions visuelles. La compilation diagnostique de référence prouve le code avant modification; l’interaction clavier, le clic natif et le rendu de la modification restent à valider après implémentation.

Voir la [spécification d’implémentation](./implementation-spec.md).
