# Index documentaire et état du dépôt — 27 septembre 2026

## Contexte

L’objectif était de rendre le dépôt plus lisible et plus rapide à reprendre pour les futurs travaux de production de contenu. Les modifications locales déjà présentes au début de l’intervention ont été conservées.

## Faits observés

- Le README racine pointait vers trois documents absents à sa racine; les versions conservées se trouvaient dans `useless/`.
- Le README proposait encore un éditeur de montage contraire aux consignes courantes.
- `docs/a revoir/` contenait des notes non triées sans point d’entrée.
- Des sondes compilées, une capture de contrôle, un fichier de métadonnées vide et une archive occupaient la racine.
- L’index `project/Index.md` annonçait cinq dossiers et cinq projets Studio dans ses mesures et tables, mais son paragraphe décrivait encore quatre.
- La consigne Obsidian nommait un chemin racine absent; le vault existant et les brouillons se trouvent sous `ESPACE_CONTENU/`.
- L’audit automatique des dossiers nécessite les services locaux. La tentative du 27 septembre a échoué à leur connexion avant toute écriture. Le dernier audit réussi consigné date du 26 septembre : cinq dossiers et cinq projets Studio, sans erreur.
- Le rapprochement demandé entre l’espace éditorial et le registre a confirmé leurs rôles complémentaires : Obsidian conserve les idées, recherches et scripts généraux; `project/<id>` reste le dossier d’exécution d’une production liée à Studio et CapCut.
- L’ancien dossier `ESPACE_CONTENU/PROJECT/0001` est intitulé « Le buffet du raton laveur » et ne correspond exactement à aucun des cinq titres du registre. L’aperçu du gestionnaire a échoué faute de service local joignable; aucun déplacement, appariement ou changement d’identifiant n’a été fait.

## Cause confirmée

Des documents historiques et des sorties de diagnostic avaient été déplacés ou ajoutés sans que les points d’entrée, liens Obsidian, références de contrat et index du dépôt suivent ces changements. L’index des projets avait gardé une phrase d’état antérieure à sa mise à jour chiffrée.

## Résolution appliquée

- Création de `docs/INDEX.md` comme carte unique des règles, dossiers, workflows et sources de vérité.
- Ajout de points d’entrée pour `ESPACE_CONTENU/`, les notes sources de `MES_IDEES/`, les brouillons Obsidian, les archives et les diagnostics.
- Réglage des dossiers de destination Obsidian sur les vrais chemins sous `ESPACE_CONTENU/`; correction des liens internes dont le préfixe de dossier manquait.
- Ajout de liens depuis l’index des brouillons vers les fiches déjà structurées. Le gros brouillon `2.md` reste actif : ses idées et références n’ont pas toutes été qualifiées, donc il n’a pas été archivé.
- Déplacement des documents et captures historiques de `useless/` vers `docs/archive/legacy-materials/`.
- Déplacement des notes de `docs/a revoir/` vers `docs/backlog/`, sans modifier leur contenu.
- Déplacement des sondes et captures de la racine vers `artifacts/diagnostics/`; déplacement de l’archive du site vers `artifacts/archives/`.
- Mise à jour des liens de README, des notes Obsidian et des références de fichiers dans les contrats qui lisaient ces anciens chemins.
- Clarification du statut historique de `OUTILS_VIDEO_OPEN_SOURCE.md` et de `docs/PRODUCTION_COMMUNE.md`; les règles courantes restent celles de `AGENTS.md`.
- Correction du chemin Obsidian dans `AGENTS.md` et du paragraphe contradictoire de `project/Index.md`.

## Prévention à conserver

- `README.md` renvoie vers `docs/INDEX.md`; ajouter ou déplacer un espace doit mettre à jour cet index et les points d’entrée Obsidian concernés.
- Garder séparés les dossiers éditoriaux `ESPACE_CONTENU/`, les dossiers de production liés à Studio/CapCut dans `project/`, la mémoire datée dans `memory/`, les archives dans `docs/archive/` et les sorties techniques dans `artifacts/`.
- Ne pas archiver `arbreDePenserBroullion/2.md` avant d’avoir relié et organisé l’ensemble de ses notes et références.
- Ne pas présenter un audit Studio/CapCut comme actuel si les services locaux n’ont pas répondu.
- Avant de déplacer une sortie publiable dans `public/demos/`, retrouver ses références d’interface.

## Validation réalisée

- Vérification des liens Markdown relatifs des nouveaux index : aucun lien manquant détecté.
- Vérification des liens Obsidian de 198 notes : zéro destination manquante; les nouveaux dossiers Inbox et Assets existent aux chemins configurés.
- Vérification des chemins déplacés : sources présentes aux nouvelles destinations; anciens répertoires `useless/` et `docs/a revoir/` absents.
- `git diff --check` ne signale aucune erreur d’espacement.
- Tentative de `pnpm run project:dossiers -- audit` : échec de connexion aux services locaux; aucune écriture n’a eu lieu.
- Aucun test applicatif, build ou contrôle CapCut n’a été lancé.

## Rapprochement des espaces éditorial et production — 27 septembre 2026

### Constat

`ESPACE_CONTENU/` contient les matières éditoriales transversales. `project/` est le registre canonique des productions liées chacune à un projet Studio et à un brouillon CapCut. Les cinq titres enregistrés ne correspondent pas exactement au titre de l’ancien dossier `ESPACE_CONTENU/PROJECT/0001` (« Le buffet du raton laveur »).

### Résolution

- Relié le parcours Obsidian au registre `project/` depuis les deux index et le workflow éditorial.
- Clarifié dans `project/AGENTS.md` que le vault éditorial ne compte pas comme dossiers Studio/CapCut et que les anciens dossiers numérotés ne sont jamais attribués manuellement.
- Gardé l’ancien dossier en place, sans fusionner son contenu dans un des cinq projets existants.

### Prévention

Lorsqu’une idée devient une production, vérifier le titre exact et employer le gestionnaire canonique pour obtenir ou confirmer la paire Studio/CapCut avant le transfert des documents propres à la production. Les notes éditoriales générales et leurs identifiants sources restent dans Obsidian.

### Validation et limite

Les cinq titres ont été comparés avec le titre de l’ancien dossier. `pnpm run project:dossiers -- preview --title "Le buffet du raton laveur"` n’a pas pu joindre les services locaux et n’a fait aucune écriture. Le transfert du dossier historique reste à reprendre quand les services répondront.
