# Projet sélectionné masqué quand ses données ne sont pas importées

Date : **16 octobre 2026**

## Constat

Dans la vidéo `20261015-2321-21.6945746.mp4`, l’accueil Desktop indique « Aucun projet importé ou sélectionné », tandis que le Navigateur affiche « Une minute pour commencer » comme projet cible et avertit que ses données métier ne sont pas importées.

## Cause confirmée

Le démarrage restaure `active_project_id` depuis les réglages SQLite. Le Navigateur résout cette identité via `project_registry`, puis vérifie séparément la présence des données métier dans `projects`. L’accueil ne cherchait le projet actif que dans `project_catalog.projects`; une identité présente dans le registre mais sans ligne métier locale était donc présentée comme si aucun projet n’était sélectionné.

L’audit `pnpm run project:registry-audit` a confirmé la synchronisation des 10 identités du registre. Cet audit ne vérifie pas la présence des lignes métier dans la table `projects`; il ne contredit donc pas l’avertissement visible dans la vidéo.

## Résolution

`app/home_dashboard_ui.rs` résout maintenant l’identité active dans le registre comme solution d’affichage lorsque les données métier locales sont absentes. L’accueil montre le titre et les identifiants du projet avec le statut « PROJET SÉLECTIONNÉ » et le message d’import. La création de plans et les autres actions restent conditionnées à la présence du projet métier local.

## Prévention

Séparer dans l’interface l’identité de projet sélectionnée de la disponibilité de ses données métier : la première peut provenir du registre synchronisé; les actions métier restent liées à la seconde.

## Validation

- `pnpm run project:registry-audit` : 10 dossiers, 10 identités Desktop, 10 projets Studio/D1; état des identités synchronisé.
- Inspection du parcours dans `home_dashboard_ui.rs`, `project_state.rs` et `flow_browser/media_import.rs` : la sélection d’identité et le blocage d’import correspondent à deux états distincts.
- Aucun test automatisé, build ou capture post-correction n’a été exécuté; l’apparence finale dans une fenêtre Desktop reste à confirmer.

## Limites / risques

Le changement ne modifie ni les identités ni les données du projet. Il n’importe pas les données métier manquantes. Le binaire Desktop déjà lancé n’intègre pas encore cette correction source.
