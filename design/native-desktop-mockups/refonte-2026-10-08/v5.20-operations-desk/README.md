# v5.20 — Journal des opérations et revue des résultats

La composition de journal et d’inspecteur est maintenant implémentée dans l’interface native sous `history_screen_ui.rs`. Le [manifeste v5.24](../observations/build-current/history-current-v524-manifest.json) compare le build avant/après et documente les deux captures finales. Le contenu React métier `/tools` n’a pas été ouvert ni modifié.

Cette reprise porte sur l’écran natif **Opérations et résultats** et les vues d’inspection de ses sorties. Les pages métier React `/tools` restent exclues. La coque native Outils web, sa WebView2 et les docks restent dans l’objectif général.

## Code actuel et capture

La capture de départ [avant implémentation](../observations/build-current/history-current-v524-active-empty.png) conserve l’ancien affichage sur une fixture active vide. Les captures finales montrent le [journal actif vide](../observations/build-current/history-current-v524-active-empty-final.png) et l’[état projectless](../observations/build-current/history-current-v524-projectless-final.png). Elles viennent du binaire `gui-diagnostics`, en 1600 × 1000, avec profils isolés sous `%TEMP%`; aucune donnée de projet de production ni fichier média n’a été lu. Voir le [manifeste et les empreintes](../observations/build-current/history-current-v524-manifest.json).

Le code courant charge les plans natifs, l’historique de scripts et, avec un projet actif, les opérations et artefacts du `projectId`. Il affiche les plans et scripts dans deux colonnes, puis empile les opérations et artefacts dans deux autres colonnes. Les aperçus image/audio apparaissent dans le flux; un aperçu vidéo utilise le dock droit. À l’état vide, les quatre panneaux laissent une grande zone sans contenu utile.

## Composition proposée

La v5.24 remplace les listes empilées par un **journal chronologique unifié**. La recherche, le filtre de source et le filtre de statut alimentent une liste responsive; choisir une entrée ouvre un inspecteur contigu. Celui-ci réunit les détails disponibles et conserve les actions natives selon le type d’entrée : ouvrir un plan, consulter erreurs/étapes/sorties, copier journaux ou JSON, et copier/exporter/ouvrir/afficher ou prévisualiser un artefact pris en charge.

La revue média dédiée de la maquette v5.20 n’est pas entièrement implémentée : les prévisualisations continuent d’utiliser les destinations et lecteurs natifs existants. Les captures v5.24 sont volontairement vides et ne prétendent pas vérifier une lecture média réelle.

| État proposé | Maquette |
|---|---|
| Journal sans sélection | [Registre unifié](native/operations-ledger-synthetic.png) |
| Run sélectionné en échec | [Inspecteur du run](native/operations-run-inspector-synthetic.png) |
| Sortie vidéo sélectionnée | [Revue d’artefact](native/operations-artifact-review-synthetic.png) |
| Aucun projet actif | [Garde du périmètre global](native/operations-projectless-empty.png) |
| Galerie | [Contact sheet v5.20](native/operations-v520-contact-sheet.png) |

Les lignes, journaux, erreurs, durées et empreintes affichés dans les maquettes sont **synthétiques**. La [correspondance détaillée code–capture–maquette](implementation-notes.md) distingue les commandes réelles des améliorations proposées.

Les états non vides, résultats nombreux, opérations longues, artefacts manquants ou modifiés, erreurs de décodage, sorties texte et reprise après fermeture restent à vérifier. `cargo check` et le build de diagnostic passent; aucun test automatisé ni parcours de commande n’a été exécuté. React `/tools` reste exclu; la coque native Outils web, WebView2 et docks reste incluse.
