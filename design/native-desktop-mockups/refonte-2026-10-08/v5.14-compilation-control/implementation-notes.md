# Compilation rapide — comparaison code, capture et v5.14

## Preuve du build actuel

- Exécutable natif `gui-diagnostics`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, viewport 1600 × 1000, thème automatique rendu clair sur cet hôte.
- Sources consultées : `native/track-content-desktop/src/app/compilation_ui.rs::compilation_module_screen` (ligne 623) et `native/track-content-desktop/src/app/module_router.rs`.
- Deux captures fraîchement prises du binaire ci-dessus : [sans projet](../observations/build-current/module-compilation-current-v514-empty.png) et [fixture liée](../observations/build-current/module-compilation-current-v514-active.png). Le profil est isolé sous `%TEMP%`; la révision de fixture reste 1 et aucune action n’a été lancée.
- La capture antérieure `module-compilation-current-fixture.png` a été prise à 11:47 alors que `compilation_ui.rs` a été modifié à 18:03. Elle est conservée comme historique, mais ne sert plus à la comparaison actuelle. Les nouvelles captures utilisent le binaire de 20:58, construit après cette modification.

## Code et capture vérifiés

| État | Capture et comportement réel |
|---|---|
| Sans projet | Le code affiche `CONTEXTE REQUIS`, `Projet et brouillon requis`, `Inspecte un brouillon CapCut lié à un projet natif avant de choisir les plans ou de lancer la compilation.` et `Choisir un projet natif…`. `Inspecter le draft et ses médias` et `Actualiser l’inspection` sont désactivés. Le clic de choix ouvre `Screen::Projects`. Aucun formulaire de compilation n’apparaît encore. |
| Fixture active | `projectId=gui-fixture`, `draftId=GUI-FIXTURE-DRAFT`, titres Studio et CapCut identiques; tous sont synthétiques. Aucun média ni rapport d’inspection n’est chargé. `Inspecter le draft et ses médias` est activé; `Actualiser l’inspection` est désactivé car aucun rapport n’existe. Aucun bouton n’a été actionné. |
| Dock | Le panneau `Infos projet` reste ouvert dans les deux captures avec le contexte du module, l’état natif et l’état du projet. Le Terminal est un autre onglet du dock. |

Le contrôle `can_inspect` exige un `draftId` non vide et l’égalité exacte entre le titre CapCut et le titre du projet. L’inspection passe par l’action `capcut.compilation-inspect`; l’actualisation utilise cette même action, mais n’est disponible qu’après le premier rapport. L’inventaire, la sélection des médias, le modèle, le précontrôle et l’ajout au draft sont rendus après le rapport. Ces états ne sont pas simulés ici.

## Écart trouvé dans l’ancienne image v5

L’image `v5-focus-workspace/native/module-compilation.png` avait été générée depuis une capture antérieure. Elle ajoutait `Changer le projet actif…`, qui n’est pas une commande de cet écran, dupliquait la garde projetless dans deux cartes et remplaçait le message actuel par un texte différent. La capture actuelle et le code contredisent ces éléments. La nouvelle proposition retire cette commande et le doublon.

## Composition v5.14

- Le shell natif sombre, le rail, les onglets et le dock `Infos projet` restent accessibles; `/tools` React n’est pas touché.
- L’état actif place l’identité du projet et du draft dans un ruban de liaison, puis donne la priorité à l’inspection en lecture seule. Les identifiants sont marqués fixture synthétique.
- L’état projectless a sa propre garde. Il reprend les textes du code, conserve le choix vers Projets et laisse visibles les deux actions désactivées.
- « Aucun rapport chargé » et « L’inventaire apparaîtra après une inspection réelle » sont une proposition de présentation pour le `report=None` actuel; aucun inventaire ni résultat n’est affirmé.
- Le bloc latéral énonce les conditions issues du garde de code (projet natif, brouillon lié, titres identiques). Il n’affiche pas de valeurs inventées.

## Correspondance des commandes

| Commande visible | Propriétaire/action | Condition observée |
|---|---|---|
| `Choisir un projet natif…` | `compilation_ui.rs` → `Screen::Projects` | Visible sans projet. |
| `Inspecter le draft et ses médias` | `start_compilation_action("inspect")` | Activé seulement si un projet a un `draftId` et des titres exactement égaux. |
| `Actualiser l’inspection` | `start_compilation_action("inspect")` | Nécessite la liaison valide et un rapport déjà chargé. |

## Mouvement proposé

- Au focus ou au survol du CTA : accent bleu de bordure/opacité en 120 ms, ease-out; aucun déplacement de layout.
- Au lancement de l’inspection, conserver les boutons en place et montrer l’état de progression réel du job. Ne pas faire apparaître l’inventaire avant réception du rapport.
- La transition projectless → Projet se limite à l’indicateur d’onglet/focus (100–140 ms); pas d’animation de cartes ou de statut persistant.

Ce mouvement reste une proposition à vérifier dans egui. Aucun réglage « réduction du mouvement » n’est revendiqué.

## États restant à examiner

Le rendu natif v5.25 implémente uniquement la garde projectless et l’état actif lié sans rapport. Le ruban projet expose les IDs et titres actuels; la garde conserve `Choisir un projet natif…` et l’inspection reste activée seulement si le `draftId` est non vide et les titres identiques. `Actualiser l’inspection` reste désactivé avant un premier rapport. Les deux captures post-build en 1600 × 1000 sont dans le [manifeste v5.25](../observations/build-current/module-compilation-current-v525-manifest.json).

Rapport chargé, médias lisibles, choix/réordonnancement, édition du modèle, durées, précontrôle, ajout au draft exact, erreurs, progression et résultat restent à capturer et à réorganiser. Le corps de l’écran après réception d’un rapport conserve encore la composition antérieure. Les captures ne prouvent pas la parité des actions ni l’accès à CapCut. `cargo check` et le build `gui-diagnostics` passent; aucun test automatisé n’a été lancé.
