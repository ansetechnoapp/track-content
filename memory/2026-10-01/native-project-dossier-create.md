# Création de projet local depuis Track Content Desktop

## Contexte

Le 1 octobre 2026, migration de l’action `project.dossier-create` vers le registre agent natif de Track Content Desktop. L’installation distribuée n’exécute pas le serveur web existant; la nouvelle voie doit créer ou reprendre un projet et sa liaison CapCut avec les outils locaux.

## Symptôme observé

Le panneau Dossiers permettait d’importer un projet et de lui créer un dossier, mais aucun script natif approuvé ne créait une nouvelle paire projet Desktop / brouillon CapCut sans API web.

## Cause confirmée

Le script historique `project.dossier-create` dépend des serveurs web locaux. Le binaire Desktop ne les installe pas. Le stockage natif possède déjà le registre de dossiers, la base SQLite, le scheduler partagé et le pont vers le registre agent, mais n’avait pas d’orchestration de création complète.

## Résolution

- Ajout de `desktop.project-dossier-create` avec précontrôle, approbation Desktop unique et bail partagé (`capcut-write`, `project-write`, `project-dossier-index`). Le script historique reste disponible.
- Le runner valide le titre exact, lit le prochain identifiant avant toute création CapCut, réutilise au maximum un brouillon au titre exact ou vérifie CapCut fermé, un modèle local vertical, les pistes et l’espace avant de créer un brouillon.
- La CLI Rust revérifie le chemin géré, le `draftId`, le nom des métadonnées et le nom de timeline. Elle enregistre projet, révision initiale et liaison unique dans une transaction SQLite puis crée le dossier local; une relance reprend l’identité déjà enregistrée.
- Le reçu d’approbation doit correspondre au script et au projet du run. Le prérequis d’Index importé et le flux sont documentés dans `native/track-content-desktop/AGENT-SCRIPTS.md`.
- L’assembleur et le smoke test du paquet exigent maintenant le manager, le runner, la nouvelle entrée du registre, ainsi que les commandes Dossiers du binaire.

## Prévention

Ne pas basculer vers l’API web dans le produit Desktop. Vérifier l’Index et le prochain identifiant avant la création, exiger l’approbation GUI à usage unique, transmettre seulement le titre et les métadonnées fournies, puis vérifier l’identité CapCut dans Rust. L’installateur doit échouer si l’un des fichiers du runner manque.

## Validation

- `cargo test --locked` : 96 réussis, 0 échec, 1 ignoré.
- `node --experimental-strip-types --test tests/project-dossier-desktop-runner.test.mjs` : 3 réussis, 0 échec; les tests vérifient le refus sans approbation, l’identité du projet approuvé et le bail mémoire/verrous du registre.
- Le plan `desktop.project-dossier-create` expose les verrous attendus et les modules Node passent `node --check`.
- La suite Rust complète passe à 96 réussis, 0 échec, 1 ignoré; le doctor valide 77 scripts agents, 5 raccourcis et 60 commandes pnpm.
- L’import réel des sept dossiers et historiques de production passe dans un stockage temporaire; le résultat est détaillé dans [Import Dossiers réel et exécution asynchrone](./native-dossiers-import-async-ui.md).
- Le paquet r6 inclut le runner, la CLI et 77 scripts; smoke CLI/GUI hors dépôt et test d’installateur passent. La création elle-même reste à exécuter avec un profil CapCut temporaire pour valider le parcours complet.

## Limites

Le registre `project/` doit d’abord être importé pour fournir `_registry/Index.md`. Aucun brouillon CapCut ni dossier de production réel n’a été créé durant ces validations. Il reste à tester la reprise et le parcours complet dans un profil temporaire CapCut, puis à inspecter la GUI installée.

## Complément de validation du 1 octobre 2026

Le test `native/track-content-desktop/packaging/test-project-dossier-create.ps1` et le smoke complet `test-runtime-package.ps1` ont réussi sur le paquet r7. Le test ciblé confirme le parcours empaqueté runner → CLI → SQLite sur un profil temporaire et une fixture CapCut synthétique : création, quatre documents, Index, opérations achevées puis reprise du même dossier (Node : 1 réussi, 0 échec, 0 ignoré). Le smoke complet vérifie l’installation temporaire, le lancement GUI/base locale, les 18 modules, les 2 pages stickman, les 77 scripts, l’aperçu et le plan CapCut, HyperFrames sans réseau, puis la désinstallation avec données conservées. La suite Rust demeure à 96 réussis, 0 échec et 1 ignoré. Le paquet r7 a été contrôlé par 7-Zip : 680 627 779 octets, SHA-256 `35A623F80F8BEB16321F04947610941D45367032E35ED9B7F4046FC4DF2A68EF`.

Limites maintenues : le brouillon était synthétique et aucun brouillon réel n’a été modifié. L’inspection visuelle egui et les opérations CapCut sur copie restent à faire.

## Vérification du paquet r8

Le 1 octobre 2026, le nouveau paquet r8 a repassé le smoke complet, qui inclut le même test de création/reprise sur fixture CapCut isolée. L’installation temporaire, le runner/CLI/SQLite, l’aperçu Dossiers, les 18 modules et 2 pages stickman, les 79 scripts et la désinstallation avec données conservées passent avec code 0. La suite Rust est à 97 réussis/0 échec/1 ignoré. Le brouillon reste synthétique; aucun projet CapCut utilisateur n’a été ouvert ou modifié. La fenêtre n’a pas été inspectée visuellement. Voir [le rapport du paquet r8](./native-release-package-r8.md).
