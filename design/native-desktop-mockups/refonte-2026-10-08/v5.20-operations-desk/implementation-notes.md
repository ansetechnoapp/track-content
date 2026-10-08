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

À l’état projectless, `history_screen` fournit deux colonnes pour les plans et scripts, puis garde hors écran la plupart des sorties projet. Avec un projet actif, il ajoute deux autres listes indépendantes. Les quatre zones scrollables et les panneaux de détail se suivent; la capture fraîche vide montre principalement quatre compteurs et un vaste espace libre. La maquette v5 précédente conservait une page dans le même shell et de grandes cartes empilées; elle ne résolvait pas la surcharge de sections quand les données arrivent.

Le journal unifié et le filtre de source sont une proposition de composition; le code actuel ne regroupe pas encore les trois familles dans une même collection. Leur ordre, les badges de statut, les nombres et les lignes d’exemple des maquettes ne décrivent aucune donnée de production. Ils servent à montrer comment les sources et identifiants natifs resteraient distincts dans une liste commune.

La maquette d’artefact déplace l’aperçu vidéo du dock droit vers une zone de travail dédiée. Le lecteur conserve les contrôles natifs et l’inspecteur garde les actions associées à la référence locale. Une implémentation devrait préserver `RightPanelTab::ArtifactPreview` ou fournir une navigation équivalente, sans copier automatiquement le fichier média.

## Capture de diagnostic

`history-current-v520-active.png` vient de `packaging/test-gui-snapshots.mjs` avec les arguments surface `history`, projet `active`, taille `1600x1000`. Ce harnais ouvre un profil temporaire séparé, crée le projet synthétique `gui-fixture`, désactive les interactions et contrôle que la révision reste 1 et qu’aucun plan ou décision humaine n’a été créé. L’environnement `TRACK_CONTENT_PROJECT_ROOT` a été dirigé vers un registre synthétique sous `%TEMP%`; le registre réel du dépôt n’a pas été consulté. La capture n’atteste ni la parité des commandes ni les parcours de lecture/export réels.

Les aperçus de runs et d’artefacts sont des illustrations synthétiques; aucun run, tâche, opération, artefact ou fichier vidéo n’a été créé ou ouvert. Voir le [manifeste](../observations/build-current/history-current-v520-manifest.json).

## Périmètre

Seul l’écran natif Opérations et résultats est couvert ici. Le reste de la navigation native et les docks sont dans la refonte globale. React métier `/tools` reste explicitement exclu; la WebView2 native et le shell Outils web restent inclus. Aucun code Rust ou React n’a été modifié dans cette tranche et aucun test n’a été lancé.
