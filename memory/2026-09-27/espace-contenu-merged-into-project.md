# Fusion de `ESPACE_CONTENU/` sous `project/espace-editorial/` — 27 septembre 2026

## Contexte

L’utilisateur a demandé la fusion de `ESPACE_CONTENU/` dans `project/`, en précisant que `project/` est la source de vérité à protéger. La session précédente avait raccordé les deux espaces par les liens et documenté le dossier historique « Le buffet du raton laveur », sans le migrer faute de services locaux.

## Faits observés

- `project/` est le registre canonique : chaque dossier numérique ↔ un `projectId` Studio ↔ un `draftId` CapCut ; cinq dossiers liés, compteur au 26/09 à prochain `00000006`.
- `ESPACE_CONTENU/` est la racine des destinations du vault Obsidian (configuration `.obsidian/app.json` à la racine du dépôt) ; 196 fichiers, dont la matière éditoriale transversale (`00_PILOTAGE`, `01_IDEES`, `02_SCRIPTS`, `03_RECHERCHE`, `MES_IDEES`, `arbreDePenserBroullion`) et l’espace historique `PROJECT/`.
- `tools/project-dossier-manager.mjs` rejetait tout dossier non numérique à la racine de `project/` (« Dossiers inattendus à la racine »).

## Cause confirmée

La fusion demandée déplace l’arbre éditorial dans le périmètre du registre. Un déplacement physique seul aurait cassé trois familles de références : configuration Obsidian, liens relatifs/wikilinks (≈55 dans l’arbre, ≈15 hors mémoire), et la garde `scanFolders` du gestionnaire.

## Résolution appliquée

- Arbre déplacé intact : `ESPACE_CONTENU/` → `project/espace-editorial/` (aucun fichier supprimé, aucun dossier-projet numérique touché, aucun identifiant modifié). `git mv` ayant échoué sur l’index lourd, déplacement par le système de fichiers ; git retrouvera les renommages au commit.
- `.obsidian/app.json` : `newFileFolderPath` et `attachmentFolderPath` pointent vers `project/espace-editorial/...`.
- Réécriture scriptée des chemins `ESPACE_CONTENU/` → `project/espace-editorial/` dans l’arbre, `README.md`, `AGENTS.md`, `docs/INDEX.md`, `docs/backlog/README.md`, `.obsidian` ; corrections manuelles de `project/AGENTS.md`, `project/Index.md`, `_templates/Template - Arbre de pensée contenu.md` et des libellés de liens devenus trompeurs.
- Contrats `project/AGENTS.md` et `project/Index.md` amendés : `espace-editorial/` est la seule exception non numérique tolérée à la racine, hors parité du registre; mention de l’ancien nom conservée comme « ex-`ESPACE_CONTENU/` ».
- `tools/project-dossier-manager.mjs` : constante `ALLOWED_NON_PROJECT_DIRECTORIES = { "espace-editorial" }` appliquée au filtre de `scanFolders`.
- Notes d’accueil et scripts corrigées en profondeur relative (`../../Index.md`, `../../../README.md`) et réorientées : les étapes `04_PRODUCTION`/`05_PUBLICATION`, supprimées la session précédente au profit du registre, pointent désormais vers `project/Index.md`.
- Comptes rendus historiques `memory/2026-09-09/*` et `memory/2026-09-27/project-documentation-map.md` laissés intacts (snapshots datés).

## Prévention à conserver

- Tout futur dossier non numérique à la racine de `project/` exige une double correction : garde `ALLOWED_NON_PROJECT_DIRECTORIES` du gestionnaire ET contrats `project/AGENTS.md`/`Index.md`. Sans les deux, l’audit doit échouer.
- Déplacer une destination Obsidian impose de corriger `.obsidian/app.json`, les wikilinks préfixés de tout le vault et les liens relatifs sortants (vérifier la profondeur réelle : `00_PILOTAGE` est à un niveau de `project/`, pas deux).
- Ne jamais réécrire un compte rendu de mémoire daté ; documenter le nouveau chemin dans la note du jour.

## Validation réalisée

- Audit des liens scripté (`.tmp/audit-links.ps1`) sur tout `project/` + fichiers externes : `link-errors=0` (les wikilinks d’images sans extension sont résolus, exemple `contact-sheet.jpg`).
- `git diff` non stagé sur les cinq dossiers numériques : vide — registre intact.
- `node --check` sur le gestionnaire modifié : OK.
- `pnpm run project:dossiers -- audit` : 5 dossiers ↔ 5 projets Studio, inventaire CapCut 23, prochain `00000006`, `errors: []` — la garde amendée accepte `espace-editorial/` sans le compter.
- `pnpm run project:dossiers -- preview --title "Le buffet du raton laveur"` (lecture seule) : succès, aucun projet Studio enregistré sous ce titre, aucun brouillon CapCut exact, prochain identifiant `00000006`. La reprise du dossier historique par le flux canonique est donc débloquée; elle n’a pas été lancée (création = écriture, hors périmètre de la fusion).

## Reprise après la fusion — 27 septembre 2026

À la demande de poursuivre l’organisation, le dossier historique a ensuite été repris correctement dans le registre canonique :

- Nouvel aperçu avec le compteur courant : prochain ID `00000007`, aucun Studio ni CapCut au titre exact. Le gestionnaire a créé le dossier et la paire locale/Studio/CapCut sous `Le buffet du raton laveur`; identifiants consignés dans `project/Index.md` et `project/00000007/Info.md`.
- Audit automatique à la fin de `create` : 7 dossiers, 7 projets Studio, zéro erreur; prochain identifiant `00000008`.
- Les sources historiques restent intactes à `project/espace-editorial/PROJECT/0001/`. Le plan et les prompts de `00000007` lient cette archive et distinguent les deux versions historiques (10 s muettes contre 67 s narrées); aucune durée ni direction n’a été devinée et aucun média n’a été produit.
- Les sept fichiers WAV/MP3 historiques du sous-dossier `SOUNDS/` étaient ignorés par Git après le déplacement. Leurs empreintes ont été vérifiées contre les blobs suivis avant la fusion (sept correspondances exactes), puis les fichiers ont été ajoutés explicitement au suivi sous leur nouvel emplacement.
- Le contrôle de liens de l’arbre éditorial a trouvé un lien relatif invalide dans `project/00000006/Prompts/Decors.md`; corrigé vers le sommaire `../Prompts.md`. L’audit final est consigné après cette correction.
