# Notes d’implémentation — v5.20

## Sources examinées

- `native/track-content-desktop/src/app/production_ui.rs::history_screen`
- `native/track-content-desktop/src/app/run_state.rs::refresh_operations`
- `native/track-content-desktop/src/app/run_state.rs::open_run`
- `native/track-content-desktop/src/app/artifact_preview_ui.rs`
- `native/track-content-desktop/src/domain.rs::RunSummary`
- `native/track-content-desktop/src/storage.rs::OperationRecord` et `ArtifactRecord`

## Comportement natif à préserver

- La recherche traverse projet, recette, script, identifiant, statut, erreur, fichier et empreinte selon la source. Le filtre de statut est alimenté par les valeurs réellement présentes.
- Les plans natifs sont récupérés sur cet ordinateur. `Ouvrir le plan` charge ses entrées et peut activer le projet exact avant d’ouvrir Nouvelle production.
- Les scripts agents sont chargés avec le `projectId` actif; sans projet, la requête utilise `desktop-global`. Les détails montrent erreurs, étapes, sorties et journaux; la copie des journaux reste disponible.
- Les opérations persistées et artefacts sont lus uniquement pour le `projectId` actif. Les sorties JSON d’une opération peuvent être copiées.
- Les artefacts conservent type, nom, MIME, référence locale, SHA-256 et prompt éventuel. Selon le type, Desktop propose copier la référence, enregistrer une copie, ouvrir, afficher le dossier, prévisualiser vidéo/image, lire l’audio ou copier les contenus texte pris en charge.
- La lecture vérifie la référence et l’empreinte avant préparation. L’image est limitée à 20 Mio et 24 mégapixels; l’audio intégré est limité à 5 minutes. Le lecteur vidéo décode localement et garde lire, recommencer et afficher la position.

## Écarts constatés

Avant la refonte, `history_screen` fournissait deux colonnes pour les plans et scripts, puis gardait hors écran la plupart des sorties projet. Avec un projet actif, il ajoutait deux autres listes indépendantes. Les quatre zones scrollables et panneaux de détail se suivaient; la capture vide montrait quatre compteurs et un vaste espace libre. L’implémentation v5.24 remplace ces sections parallèles par une collection chronologique filtrable et un inspecteur sélectionné.

Le journal unifié et le filtre de source sont maintenant implémentés. Les badges, compteurs et lignes d’exemple des maquettes ne décrivent aucune donnée de production. L’implémentation conserve les identifiants et sources natifs dans une ligne commune sans fusionner leurs portées de persistance.

L’implémentation conserve les actions natives d’artefact et leurs destinations d’aperçu existantes. Le déplacement proposé de la vidéo du dock droit vers une zone de travail dédiée n’est pas encore réalisé; aucun média n’a été ouvert pendant les captures v5.24.

## Capture de diagnostic

Les captures v5.24 ont été prises avant et après implémentation avec le binaire `gui-diagnostics`, la surface `history`, taille `1600x1000`, un profil temporaire séparé et une racine projet synthétique sous `%TEMP%`. Le projet actif `gui-fixture` reste à la révision 1. Les interactions sont désactivées; le registre de production n’a pas été consulté. Les empreintes sont consignées dans le [manifeste](../observations/build-current/history-current-v524-manifest.json). La capture ne prouve ni la parité d’action ni les parcours d’aperçu/export.

Les aperçus de runs et d’artefacts sont des illustrations synthétiques; aucun run, tâche, opération, artefact ou fichier vidéo n’a été créé ou ouvert. Voir le [manifeste](../observations/build-current/history-current-v520-manifest.json).

## Périmètre

Cette tranche implémente l’écran natif Opérations et résultats. Les états de données non vides et les commandes réelles restent à vérifier. React métier `/tools` reste explicitement exclu; WebView2 native et shell Outils web restent inclus. `cargo check` et le build diagnostic passent; aucun test automatisé n’a été lancé.
