# Capture vidéo source — réorganisation du poste de contrôle

## Sources vérifiées

- Capture du build actuel : [module-captures-current-v52.png](../observations/build-current/module-captures-current-v52.png), 1600 × 1000, feature `gui-diagnostics`, exécutable SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. Voir son [manifeste](../observations/build-current/module-captures-current-v52-manifest.json).
- Propriétaire : `native/track-content-desktop/src/app/capture_ui.rs::captures_module_screen`.
- Contrat de module et commandes : `native/track-content-desktop/src/tool_catalog.rs`, module `captures`.
- L’image v5 comparée est `v5-focus-workspace/native/module-captures.png`.

La fixture diagnostique est sans projet, draft CapCut, vidéo, rapport ou exécution de capture. Elle n’a créé aucun plan ni décision et n’a pas exécuté les boutons. Le thème Auto actuel apparaît clair dans la capture; la variante est une proposition sombre.

## Code ↔ capture actuelle

L’image actuelle montre le titre et la description du module, les champs `projectId · aucun projet` et `draftId CapCut · aucune liaison`, `Actualiser les vidéos CapCut` désactivé et l’avertissement indiquant que la source est résolue depuis le brouillon lié et qu’aucun chemin n’est accepté. Elle montre `Intervalle régulier`, `2.0`, `6`, le texte de précontrôle exact, `Confirmer le rendu local` coché, `Valider les paramètres` et `Démarrer les captures` désactivés, `Actualiser l’historique`, les deux outils vidéo et les deux raccourcis allowlistés.

Les choix de mode sont `Intervalle régulier` et `Changements de scène`; le mode scène conserve l’intervalle en mémoire. Le nombre de captures proposé par planche est 4, 6 ou 9. En l’absence de rapport source, la liste des vidéos n’est pas rendue; sans vidéo sélectionnée, le rapport, l’aperçu, les détails d’exécution et `Annuler` restent absents. Il n’y a pas d’état vide inventé pour ces zones.

## Pourquoi la v5 reste trop proche

`module-captures.png` conserve le même empilement de blocs que le code observé : contexte en tête, réglages sur une bande, boutons de validation sur la ligne suivante, puis deux cartes de commandes en colonnes. Les couleurs et dimensions changent, mais la page garde la même lecture verticale. Elle ne respecte donc pas la demande de refonte nette.

## Proposition v5.3

![Capture vidéo source · poste de contrôle reconfiguré](native/captures-control-desk.png)

La proposition place les paramètres dans un grand espace de configuration à gauche, la validation et le rendu dans une colonne séparée, puis les outils locaux et raccourcis natifs sur une rangée dédiée. Le contexte `projectId`/`draftId` devient un ruban compact. Le panneau d’inspection `Infos projet` est replié dans cette proposition; les icônes du shell conservent l’accès au panneau droit et au contexte. Le tiroir Bibliothèque reste dans le rail.

### Correspondance des contrôles

| Maquette | Source / état |
|---|---|
| `projectId` · `aucun projet`; `draftId CapCut` · `aucune liaison` | Valeurs de fixture; la liaison exige projet actif, titre CapCut exact et `draftId` identique. |
| `Actualiser les vidéos CapCut` désactivé | Activé uniquement si `link_ready` et que la lecture n’est pas déjà en cours. |
| Mode sélectionné `Intervalle régulier`; option `Changements de scène` | Choix exact du `ComboBox`; aucun mode n’est supprimé. |
| `Secondes entre les captures` · `2.0` | Valeur initiale; `DragValue` 0,1–300 par pas de 0,5. L’intervalle est conservé en mode scène. |
| `Captures par planche` · 6 | Liste exacte 4/6/9. La représentation segmentée est une proposition de contrôle. |
| Texte de précontrôle | Texte exact de `captures_module_screen`. |
| `Valider les paramètres` désactivé | Dépend de la liaison et d’une source disponible sélectionnée. |
| `Confirmer le rendu local` coché | Valeur visible de la fixture actuelle; la case reste une confirmation distincte. |
| `Démarrer les captures` désactivé | Dépend du plan correspondant aux paramètres, de la liaison, de la source sélectionnée, de la confirmation et de l’absence d’exécution active. |
| `Actualiser l’historique` | Commande visible même sans exécution récente. L’historique reste vide et n’est pas rempli artificiellement. |
| `Vérifier les outils vidéo`, `Ouvrir le préflight vidéo` | Raccourcis vers les scripts locaux du registre. |
| `Contrôler les outils vidéo locaux`, `Préflight montage vidéo` | Actions natives allowlistées par le catalogue, dans le même ordre. |

Le panneau contexte droit contient aussi le nom/description du module et son état de portage. Ces informations restent accessibles en rouvrant l’inspecteur; elles ne sont pas supprimées du produit.

## État et limites

Le contenu de la variante v5.3 a été inspecté avec l’image du binaire actuel et comparé à `capture_ui.rs` et `tool_catalog.rs`. La capture actuelle prouve le rendu, pas les clics. Les états de lecture CapCut, média disponible/indisponible, plan validé, exécution active/annulée/échouée/terminée, planches, timeline, brief, résultat consultable et erreurs de rapport restent à capturer avant leur handoff. Aucune motion nouvelle n’est ajoutée; le spinner et les libellés de chargement existants restent informatifs.

La proposition conserve la séparation `/tools` React hors périmètre. Seuls le shell natif, sa WebView et ses docks restent concernés par la refonte.
