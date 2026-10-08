# Scripts agents — comparaison code, capture et v5.18

## Éléments vérifiés

- Exécutable `gui-diagnostics`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, capture 1600 × 1000. Le thème diagnostique automatique est rendu clair par l’hôte; les propositions reprennent le thème sombre des références natives utilisateur.
- Écran : [`script_ui.rs`](../../../../native/track-content-desktop/src/app/script_ui.rs), `script_module_screen` et les gestionnaires de réponses; registre : [`agent-script-registry.mjs`](../../../../tools/agent-script-registry.mjs); pont : [`script-bridge.mjs`](../../../../native/track-content-desktop/script-bridge.mjs).
- Le registre contient 99 entrées, dont quatre portent une raison de désactivation. Le pont natif les filtre; le catalogue affiché dans l’application expose donc 95 actions.
- La [capture fraîche du build actuel](../observations/build-current/module-scripts-current-v518-active.png) est prise avec la fixture active synthétique `gui-fixture` / `GUI-FIXTURE-DRAFT`. Aucun bouton n’a été actionné. La capture charge le catalogue et l’historique en lecture seule; elle vérifie zéro run, zéro tâche et une révision projet inchangée.
- Les maquettes sont des propositions de présentation. La prévisualisation du plan HyperFrames et la vue d’exécution emploient des valeurs/journaux synthétiques clairement signalés; elles ne représentent aucun résultat système.

## Code courant confronté à la capture

| Point | Code et rendu actuels |
|---|---|
| Parcours | La page affiche en même temps le catalogue, les détails et les paramètres. La recherche porte sur id, nom, famille, description et point d’entrée; le registre est plafonné à 100 éléments. Le bouton actualise le registre. |
| Catalogue observé | 95 lignes disponibles. La première entrée `runtime.node-version` est présélectionnée après le chargement; la fiche affiche description, risque, durée, ressources et sorties prévues. |
| Précontrôle | `scripts.plan` résout les entrées et commandes. Le lancement est autorisé seulement si le plan correspond encore aux paramètres. Tout changement demande un nouveau précontrôle. |
| Accord | Les écritures et rendus exigent l’accord humain indiqué par le plan. L’application obtient un reçu d’approbation, puis lance la commande fermée; le pont vérifie à nouveau script, projet et empreinte des paramètres. |
| Exécution | `queued`/`running` déclenche une lecture d’état régulière. L’action d’annulation ne s’affiche que pour ces états; les messages du journal sont copiables et les erreurs sont visibles. L’historique se charge séparément. Le MP4 HyperFrames terminé peut demander un aperçu dans le panneau droit si son artefact vérifié est disponible. |
| Barre latérale | Le dock projet natif reste ouvert dans la capture et réduit l’espace de travail. Le panneau de droite expose le contexte/état du module; il n’est pas un terminal libre. |

## Écart fonctionnel à corriger

Le registre marque certains champs comme `hidden: true`. `script_module_screen` parcourt pourtant toutes les définitions de `inputs` sans tester `hidden`; dans l’état courant, `projectId` et `quality` de `hyperframes.render` sont donc rendus comme des champs de formulaire. Ce n’est pas cohérent avec leur contrat interne.

La proposition traite les champs internes comme des valeurs liées à la cible active, en lecture seule. La qualité affichée doit venir du paramètre résolu réel et de la commande précontrôlée. L’accord n’active le bouton qu’après que le plan correspond aux mêmes valeurs. Cette correction devra garder le contrôle d’empreinte déjà présent dans le pont; elle n’est pas implémentée ici.

## Comparaison aux anciennes propositions

- L’ancienne image v5 [`module-scripts.png`](../v5-focus-workspace/native/module-scripts.png) présente un espace générique « Tasks » et des cartes de détails. Elle ne représente ni les 95 commandes allowlistées, ni les paramètres déclaratifs, ni le reçu d’accord, les journaux, l’annulation ou l’historique. Elle ne constitue pas une référence d’implémentation.
- La v5.18 remplace le split de formulaire par un explorateur à trois panneaux — familles, catalogue filtrable et fiche d’action — puis fait passer une action choisie dans un runbook dédié. Le plan et l’accord sont réunis dans une étape de revue; les sorties et journaux ont une vue de suivi propre.
- Les quatre étapes sont des repères de navigation, pas de nouvelles capacités d’exécution. Les états du moteur restent la source des badges et du journal. Aucun pourcentage de progression n’est proposé.

## États à maintenir dans la réalisation

1. Catalogue en chargement, vide, erreur de pont, recherche sans résultat, action sélectionnée et registre actualisé.
2. Formulaire généré depuis le schéma; champs `hidden` liés et non éditables; validation des valeurs; plan manquant, plan périmé après modification, plan valide et paramètres refusés.
3. Accord requis ou inutile, reçu expiré/refusé, paramètres modifiés après accord, démarrage refusé et actions incompatibles désactivées.
4. États `queued`, `running`, annulation demandée, annulation terminée, succès, échec, sorties manquantes, détail d’une exécution historique et aperçu MP4 disponible/absent.

## Mouvement

Conserver les positions des panneaux et du scroll quand une fiche change. Transition légère de sélection (120–160 ms), puis apparition du plan après une réponse valide. Les statuts et journaux changent seulement sur événements moteur; la maquette d’exécution n’ajoute aucun indicateur numérique. « Annuler » reste visible pendant le nettoyage. Les erreurs et la confirmation ne s’effacent pas avec une animation. Respecter le réglage de réduction des animations.

`actionParityTested`, `humanApprovalTested` et `releasePackageTested` restent faux. Il s’agit d’une revue visuelle/code, pas d’une validation d’exécution.
