# Itération précédente — accueil fidèle à l’existant (sans menus ni onglets)

**Statut :** version précédente, remplacée pour la shell UI par l’itération 2 avec menu, onglets et rail de trois icônes.  
**Référence produit :** `native/track-content-desktop/src/app.rs`, accueil agents et navigation latérale.  
**Image :** [01-accueil-brouillon-pour-revue.png](01-accueil-brouillon-pour-revue.png)

## But

Améliorer la présentation visuelle de l’accueil de Track Content Desktop, sans ajouter, retirer ni redéfinir de fonctions. L’image sert à discuter de la composition; le code reste la source de vérité pour les commandes et comportements.

## Cadre et contenu à conserver

- Fenêtre Windows native, 1280 × 820 environ, Rust + eframe/egui; ne pas montrer de navigateur.
- Une navigation textuelle à gauche et une seule zone de contenu à droite.
- Marque `TRACK CONTENT`, sous-titre `Desktop · production locale`, destinations `Accueil agents`, `Projets et import`, `Importer les projets`, `Nouvelle production`, `Opérations et résultats`, `Sites et médias`.
- Recherche et les 18 modules existants dans leur ordre actuel; quand les ressources correspondent, afficher `RESSOURCES STICKMAN`, `Stickman · test mouvement`, `Stickman · modèle de scène`.
- Pied de navigation `Rust · egui · SQLite` et contexte de projet actif.
- Accueil : titre et phrase existants, carte `Contexte actif`, cinq raccourcis existants, section `Pilotage agent` avec `Plan et tâches` et `Exécutions récentes`, section `Échecs et validations à reprendre`, recherche et cartes du `Catalogue des modules`.
- Conserver les libellés, messages, résumés de modules, compteurs et états issus du code ou d’une fixture de diagnostic vérifiée.

## Fixture représentée

`Diagnostic natif — Fixture synthétique`; `projectId gui-fixture`; `draftId CapCut GUI-FIXTURE-DRAFT`; aucun plan enregistré, zéro exécution, aucun échec. Ces valeurs sont des données de diagnostic fictives et doivent rester identifiées comme telles. Ne pas inventer de tâches, médias ou exécutions pour remplir l’écran.

## Direction visuelle permise

Surfaces neutres claires, texte net, cyan discret pour la sélection et les actions existantes, cartes cohérentes, marges et espacements réguliers, hiérarchie typographique plus claire. Garder les mêmes informations et commandes. Le catalogue peut défiler sous la fenêtre.

## Interdictions

Aucun chat IA ou conversation, menu File/Edit/View/Help, onglets, rail d’icônes, panneau secondaire, liste de fichiers récents, écran Paramètres, nouvelle destination, bouton, réglage, statut ou parcours. Ne pas transformer le produit en éditeur de timeline.

## Revue

Comparer les libellés et les surfaces à `src/app.rs`. Les images raster peuvent déformer du texte; corriger ou annoter toute divergence avant une éventuelle intégration UI. Cette maquette n’est ni une spécification d’interaction ni une approbation du design.