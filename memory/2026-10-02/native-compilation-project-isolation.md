# Isolation des résultats Compilation

## Contexte

Audit d’isolation par `projectId` et de consultation des artefacts dans Track Content Desktop, le 2 octobre 2026.

## Symptôme observé

L’écran Compilation filtrait ses opérations et artefacts par `tool_id` seulement et lisait les fichiers reçus directement avec `read_to_string`. Cette liste dépendait implicitement de l’actualisation projet-scopée de `self.operations`/`self.artifacts` et ne réutilisait pas les contrôles de taille, empreinte, chemin, copie et prévisualisation déjà offerts par les actions communes.

## Cause confirmée

Le code de rendu ne répétait pas explicitement le contrôle du `projectId` lors de l’affichage. La lecture directe des reçus contournait le service commun de consultation d’artefacts.

## Résolution

- Ajout de `project_tool_artifacts`, qui conserve uniquement les artefacts dont le `project_id` et le `tool_id` correspondent tous les deux.
- Historique et reçus Compilation filtrés explicitement par le projet actif et le module.
- Remplacement des boutons de lecture directs par `module_artifact_actions`; le lecteur partagé des artefacts est dessiné dans l’écran.
- Mise à jour du statut natif et de la ligne de parité.
- Ajout d’un test où un reçu d’un autre projet et un artefact d’un autre module doivent tous deux être écartés.

## Prévention

- Même quand une liste est actuellement chargée avec une requête projet-scopée, vérifier explicitement `projectId` au point de rendu UI.
- Utiliser les actions partagées de résultats plutôt qu’une lecture de fichier directe afin de conserver les contrôles de chemin, empreinte, taille, copie et export.
- Tester les listes avec des données de plusieurs projets pour prévenir les fuites d’artefacts.

## Validation

- Test ciblé `app::artifact_path_tests::compilation_artifact_results_are_isolated_by_project_and_tool` : réussite.
- `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml` : 117 réussis, 0 échec, 1 test D1 local ignoré.
- `git diff --check` : code 0; seules les notifications habituelles LF/CRLF sont présentes.

## Limites / risques

Le paquet r28 et l’installation utilisateur précèdent cette correction Compilation; la correction reste dans les sources en attente du prochain paquet. Aucun reçu d’un autre projet réel n’a été consulté, aucun projet CapCut utilisateur n’a été ouvert et aucune écriture n’a été faite.
