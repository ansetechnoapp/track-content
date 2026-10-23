# Implémentation — Comparaison vidéo A + vidéo B

## Cadre

- Cible : module natif `comparison`, viewport `1280 × 820`, shell réel Track Content Desktop.
- Projet d’observation : « Une minute pour commencer », `projectId` et `draftId` visibles dans les captures, révision comparaison 1.
- Preuve avant : captures live de l’ancien écran, bundle `2a3eb3faf3780c90e26c6e2a3b54b70e5fdba407a749f19730fa28f7d0abd23d`.
- Après : captures live du bundle compilé `c2ad23cd9216fafcbcdc048b9500005503d9119257a5683a3224c58a25d6540a`, dock masqué puis affiché. Les PNG des propositions SVG pré-code sont conservés séparément dans le dossier parent.

## Structure appliquée

1. **Bandeau projet et actions** — conserve le nom, les identifiants `projectId`/`draftId`, la révision et les messages d’état; garde les commandes existantes **Changer de projet actif…**, **Enregistrer le brouillon dans le projet**, **Exporter manifeste et plan** et **Recharger explicitement le projet actif**.
2. **Navigation locale en quatre étapes** — **Sources**, **Séquence**, **Données & récit**, **CapCut & résultats**. La sélection change le groupe affiché dans le même module; elle ne change ni le projet, ni le brouillon, ni l’état de sauvegarde.
3. **Sources, étape initiale** — deux fiches symétriques portant les contrôles A/B existants : registre du projet, sélecteur, choix/import local, FFprobe, édition de source, aperçu et états de progression/annulation.
4. **Séquence** — modèle et format, comparateur actif, paramètres des nouvelles pistes CapCut, édition de timeline et commande d’ajout de segment.
5. **Données & récit** — minimum/maximum A/B, devise et région, hypothèses, inclus/exclus, accroche, révélation, appel à l’action, notes de voix off/musique, réglages audio et intro motion.
6. **CapCut & résultats** — erreurs et avertissements du précontrôle, manifeste/plan à copier et exporter, résultats récupérables, historique et raccourcis de précontrôle/ajout CapCut avec confirmation actuelle.

## Réponse au dock constatée dans le code et les captures

Le dock reste contrôlé par l’état partagé existant. **Masquer le panneau Ctrl+J** et **Afficher le panneau Ctrl+J** ne changent pas. Il garde son onglet Navigateur et sa session quand il est masqué. Le module utilise la largeur effective après le dock :

- `ui.available_width() >= 900 pt` : rail d’étapes vertical.
- `ui.available_width() < 900 pt` : rail transformé en grille `2 × 2`.
- `ui.available_width() >= 700 pt` : fiches A/B côte à côte; en dessous, elles s’empilent. Les sélecteurs du registre A/B s’empilent aussi sous `700 pt`.

Les captures réelles confirment le rail et les deux colonnes sans dock, puis la grille et la colonne réduite avec dock à `1280 × 820`. Ces seuils dépendent de la largeur centrale, pas seulement de la largeur de fenêtre.

## Textes, valeurs et états à garder

- Texte d’introduction intégral : « Prépare la timeline comparative. Le précontrôle et l’ajout CapCut sont des actions séparées : seules les sources déjà présentes dans le brouillon lié peuvent être réutilisées, sans importer de nouveaux médias vidéo. »
- Projet, identifiants, révision, modèle `Plein écran puis comparaison`, format `1080 × 1920 · 30 i/s`, cases à cocher et statut de registre viennent de la capture live.
- **Enregistrer le brouillon dans le projet** reste désactivé lorsque la fiche est propre; export et rechargement gardent les conditions actuelles.
- Les labels détaillés des sources, prix, segments, audio, résultats et commandes CapCut sont ceux de `comparison_ui.rs`. La navigation les répartit, elle ne les remplace pas.
- Garder les états sans projet, chargement, erreur de chargement, modifications non enregistrées, import et annulation, FFprobe/progression SHA-256, aperçu, avertissements/blocages, résultats, historique et confirmation d’écriture CapCut.
- Les contrôles d’aperçu, d’import, de préflight et d’écriture CapCut gardent leurs gardes existantes. Cette proposition ne corrige pas leur comportement.

## Revue visuelle post-build

- Les captures Après sont des PNG natifs du bundle compilé, pas des images composées. Le même écran, projet et viewport sont présents dans les deux captures Après.
- À dock masqué, le module reprend la largeur et montre le rail vertical ainsi que les fiches A/B côte à côte. À dock affiché, l’état `panel.visible: true` est confirmé et le menu local devient une grille compacte.
- Le framebuffer egui n’inclut pas le contenu de la fenêtre enfant CEF. La zone du viewport navigateur paraît blanche dans la capture du dock affiché; la capture prouve l’état du dock et la largeur occupée, pas les pixels du site.
- Compilation du bundle réussie; `rustfmt --check` réussi pour `comparison_ui.rs`. Aucun test automatisé n’a été lancé.
