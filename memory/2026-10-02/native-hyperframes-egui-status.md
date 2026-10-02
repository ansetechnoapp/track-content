# Statut natif HyperFrames corrigé

## Faits observés

- `hyperframes_module_screen` expose le choix `preview`/`final`, `hyperframes.preflight` et `hyperframes.render` via le formulaire générique allowlisté et l’approbation Desktop.
- `refresh_hyperframes_progress` lit le journal de progression de façon bornée et vérifie le `projectId` et le `runId`; `process_hyperframes_script_result` vérifie les reçus, inscrit les sorties et les opérations dans SQLite.
- Les résultats sont présentés avec ouverture du fichier, accès au dossier, copie du chemin et copie du rapport. Le module n’appelle pas le lecteur vidéo intégré dédié dans cet écran.
- Le catalogue CLI décrivait à tort le rendu depuis egui, le suivi de progression, le runtime embarqué et l’installateur comme manquants. Le ZIP r23/r24 et les tests de packaging établissent leur présence; ils ne prouvent pas un vrai rendu HyperFrames.

## Résolution et prévention

Le champ `native_status` annonce maintenant le formulaire egui, la confirmation, le bail, le suivi/annulation et l’inscription SQLite. Il maintient le statut `native_adapter_partial`, car aucun rendu réel n’a été exécuté depuis l’interface installée et le lecteur dédié n’a pas été validé visuellement. Un test Rust verrouille le statut partiel et les actions egui déclarées.

## Validation réalisée

- Cargo : 115 tests réussis, 0 échec, 1 ignoré.
- ZIP r24 : 7-Zip, smoke runtime extrait depuis l’archive, CLI 18/2/83, audit scripts 32/32 et installateur passent.
- Le précontrôle et HyperFrames check sont exécutés hors réseau; aucun rendu réel n’a été lancé et aucune donnée CapCut utilisateur n’a été touchée.
