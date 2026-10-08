# Notes d’implémentation — v5.19

## Sources natives examinées

- `native/track-content-desktop/src/app/workspace_screens_ui.rs::projects_screen`
- `native/track-content-desktop/src/app/workspace_screens_ui.rs::import_screen`
- `native/track-content-desktop/src/app/project_state.rs`
- `native/track-content-desktop/src/app/project_coordinator.rs`
- `native/track-content-desktop/src/app/project_root.rs`
- `native/track-content-desktop/src/app/gui_diagnostics.rs`

Le registre canonique `project/` conserve les identités. L’écran Projets reflète la synchronisation, les états actif/archivé, les liaisons CapCut et le flux de création à titre exact. L’import natif accepte une base D1 en lecture seule et un export JSON localStorage/IndexedDB, avec aperçu, empreinte, règles d’idempotence et reçu.

## Preuves et limites

Les captures du build actuel sont [Projets avec fixture active](../observations/build-current/projects-current-v519-active.png) et [Import sans source sélectionnée](../observations/build-current/import-current-v519-empty-sources.png). Le profil et la racine de diagnostic sont temporaires. La racine de projet contient seulement des fichiers de fixture synthétique; les captures affichent une fixture active et plusieurs entrées de démonstration. Le registre de production n’a pas été lu. Aucune synchronisation manuelle, création, importation, activation, opération, tâche ou exécution n’a été déclenchée.

Le parcours de création garde le précontrôle lié au titre exact. Si le titre change, l’aperçu précédent doit être invalidé; la confirmation doit comparer le titre affiché et le dossier proposé à ceux du précontrôle. La maquette n’introduit pas d’écriture avant cette confirmation.

Les aperçus D1 et navigateur sont des données de mise en page synthétiques, pas des captures d’un vrai fichier. La base D1 de la scène n’a pas été ouverte et aucun export JSON réel n’a été choisi. L’état illustratif est indiqué dans les images et les empreintes sont fictives.

## Écarts constatés et corrections proposées

1. `projects_screen` affiche le chemin absolu `root.display()` en permanence. La proposition retire ce chemin de la lecture courante; un contrôle secondaire peut permettre de le copier ou de l’inspecter.
2. La carte du projet actif affiche encore `Activer`. La proposition remplace cette action par un état actif, tout en gardant les commandes existantes d’ouverture du dossier et de sélection des autres projets.
3. La création demeure une action à confirmation explicite. La proposition matérialise le titre exact, le précontrôle, sa cible et la confirmation comme étapes distinctes.
4. L’import D1 et l’export navigateur ont des formats et des limites différents. La proposition commence par choisir la source, puis adapte l’aperçu aux décisions propres à cette source.
5. Les aperçus de revue ne peuvent être considérés comme des reçus ou des résultats d’import. Le parcours réel doit garder la source intacte, relire son empreinte juste avant la copie et afficher un reçu seulement après le retour natif.

La galerie v5 antérieure regroupait les projets et l’import dans une seule vue. Ces propositions changent le modèle de navigation et la composition du travail : registre avec inspecteur, création guidée, choix de source puis revue spécifique. Elles ne sont pas une simple variation de couleurs ou d’espacement.

## Hors de cette tranche

Cette reprise documente et maquette uniquement les destinations natives Projets et Import. Elle n’édite aucun code UI Rust ou React. Les pages métier React `/tools` restent explicitement exclues. Le shell natif Outils web, WebView2 et docks restent dans l’objectif global. La présente tranche n’exécute aucun test.
