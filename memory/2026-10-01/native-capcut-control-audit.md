# Audit natif du Control Room CapCut

## Contexte

Le module CapCut du prototype Track Content Desktop ne faisait jusque-là qu’exposer l’inventaire et des commandes CapCut allowlistées. L’objectif de cette tranche était d’ajouter l’inspection native du brouillon déjà lié, sans toucher à la timeline.

## Symptôme observé

Le Control Room web expose un audit de raccords, mais l’écran Desktop ne pouvait pas l’exécuter ni conserver son rapport dans Opérations et résultats.

Lors de la validation installée avec un `OutputRoot` temporaire, l’assembleur a aussi commencé à recopier l’ancien dossier `native/track-content-desktop/dist` dans le staging du nouveau paquet.

## Cause confirmée

Il manquait une opération fermée du pont Node, une vérification du lien Studio/CapCut persisté et un écran natif consommant le rapport d’inspection existant.

## Résolution

- Ajout de `tools/capcut-control-native-service.mjs` : lecture seule de `track-content.db`, contrôle exact du `projectId`, du `draftId` et des titres, résolution du seul brouillon CapCut local reconnu qui porte ce `draftId`, puis inspection avec le service Control Room existant.
- Ajout de l’action versionnée et fermée `capcut.audit` au pont Node et de la commande CLI `capcut audit <project-id>`; aucune entrée de chemin utilisateur ni commande shell n’est acceptée.
- Ajout de l’écran CapCut egui : résultat résumé et détaillé, copie/export JSON, ouverture du rapport conservé et inscription de l’opération et de l’artefact sous le projet Desktop.
- Ajout à l’écran CapCut d’un historique filtrable des opérations SQLite du projet actif, avec états, erreurs, entrées/sorties et actions de copie; un raccourci ouvre également l’historique général filtré sur CapCut.
- L’assembleur exclut maintenant toujours son ancien dossier `dist`, même quand la nouvelle sortie est ailleurs; l’exécution initiale a été interrompue avant archivage pour ne pas livrer un paquet imbriqué.
- Mise à jour du catalogue, du guide CLI, du tableau de parité et du README; le module reste explicitement partiel, car l’édition, l’application/le retrait de transitions et l’historique métier ne sont pas portés.

## Prévention

Un audit doit toujours retrouver son brouillon par le lien persistant exact, refuser les titres non identiques et refuser les identifiants locaux ambigus. Il reste en lecture seule; toute opération future qui écrirait dans CapCut devra conserver les confirmations, sauvegardes et gardes existantes et être testée sur copie.

## Validation

- Fixtures Node : le brouillon unique lié est inspecté et le `draft_content.json` reste octet pour octet identique; les titres différents et les doublons de `draftId` sont refusés.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 74 tests réussis, 0 échec.
- Smoke test sur un paquet temporaire reconstruit : CLI installée 18 modules/2 pages avec `capcut audit <project-id>` et service Node embarqué, catalogue stickman 3 presets/9 poses, export MP4 décodé par FFmpeg, précontrôle HyperFrames et `check` réussis avec réseau bloqué, désinstallation laissant le témoin de données; archive temporaire 426,7 Mio.
- Le premier staging a révélé la copie de l’ancien `dist`; l’archive imbriquée n’a pas été livrée. L’exclusion permanente du dossier `dist` a réduit l’archive temporaire propre à 426,7 Mio. L’arrêt du premier staging avant archivage a laissé son dossier incomplet dans `%TEMP%`, car la politique d’exécution a refusé sa suppression récursive.
- Le premier lancement du smoke test a révélé une chaîne PowerShell invalide dans un message contenant une apostrophe typographique; le message a été réécrit sans apostrophe, puis le smoke test complet a réussi.
- L’interface Windows et l’audit sur un brouillon réel lié n’ont pas été lancés dans cette validation.

## Limites / risques

Ce travail ajoute seulement un audit en lecture seule et son historique SQLite. L’édition et l’application/retrait des raccords et l’import de l’historique métier antérieur restent à faire. La validation du paquet vérifie la CLI, pas l’ouverture visuelle egui ni un brouillon CapCut réel. L’archive de test est dans `%TEMP%`; elle ne remplace pas la distribution existante.

## Mise à jour : planification et contrôle des transitions

### Symptôme observé

La tranche transition partagée ajoutait des actions GUI de plan, application, retrait et restauration. En examinant le lanceur fermé, le chemin `action=restore` sautait la vérification de l’approbation malgré l’entrée de registre déclarée `desktopApprovalOnly` avec risque `write`.

### Cause confirmée

La condition d’approbation excluait à tort la chaîne `restore`, tandis que `apply` et `remove-all` consultaient la table action → script approuvé. Le parseur acceptait aussi certains champs connus mais sans sens pour l’action choisie. Enfin, le résolveur Python pouvait se rabattre vers un Python système ou celui du dépôt même quand le dossier runtime Desktop était déclaré.

### Résolution

- Exiger pour toute mutation l’identifiant d’approbation, le script approuvé correspondant à l’action et le `projectId` exact; `restore` utilise maintenant `capcut.transitions-restore`.
- Rejeter les options incohérentes selon l’action, exiger le choix d’une transition pour `apply` et une sauvegarde connue pour `restore`, et borner les slugs.
- Quand `TRACK_CONTENT_DESKTOP_RUNTIME_DIR` est présent, utiliser seulement son `python/python.exe`; s’il manque, arrêter avant d’appeler l’adaptateur.
- Documenter la commande de plan en lecture seule, le parcours GUI approuvé et les limites encore ouvertes dans le guide d’exécution, le README et le tableau de parité.

### Prévention

Toute nouvelle action d’écriture CapCut doit avoir un scriptId d’approbation dédié, être liée au projet et à ses paramètres exacts, refuser les champs hors contrat et résoudre ses runtimes depuis le paquet Desktop. Les validations de code ne remplacent pas un essai sur copie de brouillon.

### Validation

- Node ciblé `capcut-control-native-runner`, service d’audit et pont Desktop : 11 tests réussis.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 75 tests réussis.
- `pnpm run scripts:doctor` : catalogue valide, 76 scripts, 5 raccourcis et 60 commandes pnpm.
- `git diff --check` ne signale aucune erreur de diff; Git affiche seulement des avertissements de conversion LF/CRLF sur les fichiers existants.
- Aucun brouillon CapCut réel n’a été modifié. Le paquet temporaire déjà testé dans l’entrée précédente précède l’ajout des transitions; il ne valide donc pas leur présence dans un installateur.

### Limites / risques

Le parcours de transitions n’a pas encore été vérifié sur une copie CapCut ni dans l’interface Windows. L’inspecteur par raccord avec notes/aperçus, les templates personnalisés, l’historique importé et la reprise/annulation sur copie restent à valider ou à raccorder. Le premier staging temporaire incomplet mentionné plus haut n’a pas pu être supprimé car la politique d’exécution a refusé l’opération récursive.
