# v5.20 — Journal des opérations et revue des résultats

Cette reprise porte sur l’écran natif **Opérations et résultats** et les vues d’inspection de ses sorties. Les pages métier React `/tools` restent exclues. La coque native Outils web, sa WebView2 et les docks restent dans l’objectif général.

## Code actuel et capture

La capture fraîche du build est [l’écran avec une fixture active et vide](../observations/build-current/history-current-v520-active.png). Elle provient du binaire `gui-diagnostics` 1600 × 1000. Le profil Desktop est isolé sous `%TEMP%`; `TRACK_CONTENT_PROJECT_ROOT` pointe vers une racine synthétique. Le seul projet est `gui-fixture`; runs, tâches, opérations et artefacts sont à zéro. Aucun vrai projet ou fichier média n’a été lu. Voir le [manifeste et les empreintes](../observations/build-current/history-current-v520-manifest.json).

Le code courant charge les plans natifs, l’historique de scripts et, avec un projet actif, les opérations et artefacts du `projectId`. Il affiche les plans et scripts dans deux colonnes, puis empile les opérations et artefacts dans deux autres colonnes. Les aperçus image/audio apparaissent dans le flux; un aperçu vidéo utilise le dock droit. À l’état vide, les quatre panneaux laissent une grande zone sans contenu utile.

## Composition proposée

La v5.20 remplace les listes empilées par un **journal chronologique unifié**. Un filtre par type complète la recherche et le statut; choisir une entrée ouvre un inspecteur contigu. L’inspecteur réunit les détails du run, son erreur, les étapes, les journaux et les sorties déclarées. Les entrées de plans gardent « Ouvrir le plan » et son comportement natif, qui peut activer le projet exact puis ouvrir la production.

La revue média dispose d’un espace central dédié pour lire une sortie, consulter son SHA-256 et retrouver copier, exporter, ouvrir et afficher le dossier. Elle conserve le décodage local et le contrôle de position. Ce déplacement du dock étroit vers l’espace principal est une proposition de navigation et d’usage; aucune commande de média n’a été exécutée pour produire ces maquettes.

| État proposé | Maquette |
|---|---|
| Journal sans sélection | [Registre unifié](native/operations-ledger-synthetic.png) |
| Run sélectionné en échec | [Inspecteur du run](native/operations-run-inspector-synthetic.png) |
| Sortie vidéo sélectionnée | [Revue d’artefact](native/operations-artifact-review-synthetic.png) |
| Aucun projet actif | [Garde du périmètre global](native/operations-projectless-empty.png) |
| Galerie | [Contact sheet v5.20](native/operations-v520-contact-sheet.png) |

Les lignes, journaux, erreurs, durées et empreintes affichés dans les maquettes sont **synthétiques**. L’aperçu vidéo indique qu’aucun média réel n’a été ouvert. La [correspondance détaillée code–capture–maquette](implementation-notes.md) distingue les commandes réelles des améliorations proposées.

Les états de résultats nombreux, d’opérations longues, d’artefact manquant ou modifié, d’erreur de décodage, de sortie texte et de reprise après fermeture restent à maquetter avant le développement. Cette tranche ne modifie aucun code d’interface et n’exécute aucun test.
