# Scripts agents — comparaison code, capture et v5.18

## Baseline comparée

Avant l’implémentation, la capture fraîche [du build actuel](../observations/build-current/module-scripts-current-v518-before.png) montrait un écran en deux panneaux : catalogue à gauche, fiche/formulaire/précontrôle/exécution/historique réunis à droite. Le build était `gui-diagnostics`, SHA-256 `62557ebf0604cb745f906721f754ff9df95f0b0e1445307b50301aadf7bd2824`, à 1600 × 1000. Le catalogue courant avait 97 actions alors que les propositions d’octobre et leur ancien manifeste en indiquaient 95. La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` était synthétique, sans média ni vrai brouillon; aucun bouton n’a été actionné.

La source est [`script_ui.rs`](../../../../native/track-content-desktop/src/app/script_ui.rs), gestionnaire `script_module_screen` et réponses du pont; l’état appartient à `ScriptUiState` dans [`app_state.rs`](../../../../native/track-content-desktop/src/app/app_state.rs). Le registre autoritatif est [`agent-script-registry.mjs`](../../../../tools/agent-script-registry.mjs), servi par [`script-bridge.mjs`](../../../../native/track-content-desktop/script-bridge.mjs). Le pont filtre les entrées désactivées; les compteurs de l’écran sont calculés depuis sa réponse, sans liste d’actions figée dans l’UI.

## Correspondance et comportement livré

| Partie | Baseline observée | Implémentation v5.18 |
|---|---|---|
| Sélection | Recherche catalogue et liste de 97 actions dans un panneau, détails et paramètres dans l’autre. | Étape Catalogue avec famille, liste d’actions filtrée et fiche dédiée; trois panneaux à grande largeur. En fenêtre étroite, famille dans un sélecteur puis liste et fiche côte à côte. Recherche/famille ne remplacent pas la sélection active. |
| Paramètres | Paramètres et précontrôle cohabitaient avec catalogue et exécution. La vue directe rendait aussi les champs `hidden`. | Formulaire associé à la fiche sélectionnée. Les champs internes ne sont pas éditables : `projectId` vient du projet Desktop actif, les valeurs masquées déclarées par le registre gardent leur défaut. Les champs liés CapCut et Motion restent verrouillés sur leur contexte natif. Les champs requis vides bloquent la demande de plan. |
| Précontrôle | La commande `plan` renvoyait les paramètres résolus et la commande allowlistée. | Étape séparée. Le plan exact est affiché avant lancement; la comparaison vérifie l’action, `resolved_inputs`, le `projectId` exact utilisé pour créer le plan et les identifiants brouillon/demande liés. Un changement de projet invalide donc aussi un plan sans champ projet explicite. Une erreur de pont arrête l’indicateur d’attente et permet de réessayer. |
| Confirmation | L’accord était combiné au panneau de paramètres et activé par défaut dans l’état UI. | Écran de revue distinct, empreinte/commande/sorties visibles et case d’autorisation initialement décochée. L’accord moteur est demandé uniquement après cette action utilisateur; le bouton reste bloqué tant que le plan n’est plus identique ou que le reçu arrive. Un reçu retardé est ignoré si action, projet ou paramètres ont changé; revenir au plan annule aussi l’attente locale. |
| Résultats | État courant, annulation, journaux, sorties, historique et aperçu MP4 cohabitaient avec le formulaire. | Étape dédiée aux données retournées par le moteur; journal copiable, sortie exacte, recherche d’historique séparée, choix d’une exécution passée et aperçu MP4 vérifié conservés. Pendant `queued`/`running`, l’étape Résultats reste active et l’annulation est visible. Aucun pourcentage synthétique n’est ajouté. |

## Capture après implémentation

Les images du [manifeste de comparaison](../observations/build-current/module-scripts-current-v518-implementation-manifest.json) viennent du build final `gui-diagnostics`, SHA-256 `ab7e29dfc6b12860ee4707f823e60b4e1b92f1c1441b6dcebd40459788370826`. Les états capturés sont :

- [Catalogue actif synthétique, 1600 × 1000](../observations/build-current/module-scripts-current-v518-active-final.png)
- [Catalogue sans projet actif, 1600 × 1000](../observations/build-current/module-scripts-current-v518-projectless-final.png)
- [Catalogue actif, 980 × 680](../observations/build-current/module-scripts-current-v518-active-narrow-final.png)
- [Écran avant implémentation](../observations/build-current/module-scripts-current-v518-before.png)

Le profil diagnostique rend le thème `Auto` en clair. La capture étroite montre le haut du catalogue et sa zone défilante; elle ne représente pas un écran complet en hauteur. La fixture n’a pas changé. Aucun script, précontrôle, accord humain, run ou rendu n’a été lancé/créé.

## Vérifications et limites

`cargo check --features gui-diagnostics`, le build ciblé, `rustfmt --check` et `git diff --check` passent. Aucun test n’a été lancé. Les images actives, projectless et étroites ont été reprises depuis ce binaire puis inspectées visuellement; elles valident la disposition du catalogue, pas les étapes postérieures. Le précontrôle réel, l’erreur de validation, le reçu d’accord, l’exécution, l’annulation, les journaux réels, la reprise et l’aperçu MP4 restent à valider avec des parcours dédiés. Le thème sombre natif de la capture utilisateur n’a pas été observé après implémentation.

Les changements d’étape sont immédiats; aucun mouvement d’interface n’a été ajouté. La transition de 120–160 ms reste une recommandation non livrée, car l’application n’expose pas de réglage de réduction du mouvement pour cette page. La page React métier `/tools` n’a pas été modifiée; le shell natif Outils web, WebView2 et docks ne sont pas dans cette tranche.
