# Convertir les légendes CapCut — disposition appliquée et preuves live — 23 octobre 2026

## Changements appliqués

J’ai réorganisé l’écran natif `reuse` pour que sa disposition change réellement avec la largeur disponible :

1. **Dock droit masqué :** les cartes **Contexte d’exécution**, **Actions natives déjà raccordées** et **Résultat natif · précontrôle et conversion** sont alignées en trois colonnes. Le volet d’inventaire fermé et **Copier l’identifiant du module** partagent une ligne de pied de page.
2. **Dock droit affiché :** les trois cartes s’empilent dans la zone centrale rétrécie. Les deux actions sont côte à côte. Le volet d’inventaire reste sur la première ligne du pied de page; le bouton de copie est aligné à droite sur la seconde, pour éviter le chevauchement.
3. **Contenu métier conservé :** titre, résumé, projet, IDs, libellés, commandes raccordées, résultat vide, dock et comportement des contrôles n’ont pas changé.

Les captures « après » qui suivent sont des snapshots du framebuffer natif du bundle recompilé, et non des maquettes. Elles ont été prises au même viewport de 1280 × 820, avec le même projet et le même brouillon que les captures « avant ». Aucun des deux boutons métier n’a été déclenché.

## Avant / après — dock droit masqué

| Avant — bundle précédent | Après — bundle recompilé |
|---|---|
| ![Avant, dock droit masqué, capture native live](implementation-captures/before-panel-hidden-live-1280x820.png) | ![Après, dock droit masqué, capture native live](implementation-captures/after-panel-hidden-live-1280x820.png) |

## Avant / après — dock droit affiché

| Avant — bundle précédent | Après — bundle recompilé |
|---|---|
| ![Avant, dock droit affiché, capture native live](implementation-captures/before-panel-visible-live-1280x820.png) | ![Après, dock droit affiché, capture native live](implementation-captures/after-panel-visible-live-1280x820.png) |

## Identité et portée de la preuve

- **Avant :** bundle `dd195e584e9fdce54d334b3ef2e85dc75c4548fe3561999cae1aa095610a0ebb`, session `f9e349f0-2eec-4486-b57d-a9454c566c45`.
- **Après :** bundle `1c8f605c4260bd9cf546c738706249de2a5c0b7d487c3f15b02c9489db3dd2a2`, session `ad49c355-445b-4055-874a-b9248890b025`, exécutable SHA-256 `9e8461e4f947ff57286927ba7d0f817fbb2c57f85dd4c3e165db245820434859`.
- **État commun :** projet **Une minute pour commencer**, `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId` `94D1C057-99FA-46BF-B50-E5D052FBC705`, résultat vide, aucun run.
- **Code modifié :** `native/track-content-desktop/src/app/module_router.rs` pour la disposition adaptative de `reuse`; `native/track-content-desktop/src/app/script_ui.rs` pour rendre les commandes dans la carte Actions sans cadre imbriqué.
- **Compilation :** `Build-AgentUpdate.mjs --diagnostics` a publié le bundle après. La compilation s’est terminée avec succès et 43 avertissements Rust.
- **Limite de capture :** le snapshot atteste la composition native egui et les largeurs du dock; il n’inclut pas le document rendu dans la fenêtre enfant CEF. Le statut live signalait **Le pont des scripts agents ne répond plus**. Les boutons métier n’ayant pas été actionnés, les commandes et leurs résultats n’ont pas été vérifiés.

Les anciennes images `after-panel-closed-proposal.png` et `after-panel-open-proposal.png` restent archivées comme propositions statiques; elles ne sont pas les preuves du changement appliqué. Les dimensions, breakpoints et contrôles conservés sont documentés dans [la spécification d’implémentation](implementation-spec.md).
