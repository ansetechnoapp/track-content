# Séparation de la barre de timeline — 29 octobre 2026

## Demande

La demande consiste à garder une partie des commandes de la timeline à gauche et l’autre à droite, comme sur la capture de référence CapCut. Le contenu de la capture sert de repère visuel; il n’ajoute pas de consignes produit.

## Proposition avant code

La maquette [1280 × 820](proposal-native-compact-1280x820.png) reprend la capture native de départ et déplace uniquement le groupe de commandes complémentaires vers le bord droit de la timeline. Les commandes de chaque groupe gardent leur ordre, leur libellé et leur état. Les recadrages [avant](baseline-native-toolbar-row-1280-tight.png) et [proposition](proposal-native-toolbar-row-1280.png) facilitent la comparaison de la barre.

La source est la capture egui réelle du 29 octobre, sur **Expérience avec une bouteille Mirinda**. Le dossier [preuve live du partage de passages](../agent-context-share-2026-10-28/live-proof/README.md) documente le binaire d’origine (`6E213FE6D24B67F14B35449A70DAEAA2D5124F6A7FA0BF53426689E06810F193`) et les empreintes des captures. La proposition est un montage de conception sur cette capture; elle ne prouve pas une implémentation ou un rendu post-build.

## Spécification

La [spécification d’implémentation](implementation-spec.md) identifie les commandes des deux groupes, leur comportement à conserver et la règle de retour à la ligne.

## État

La séparation est appliquée dans `editing_studio_rush_ui.rs::toolbar`. Les commandes de montage restent à gauche; micro, aimantation, liaison, zoom, ajustement et partage sont regroupés à droite. Si l’espace restant après les commandes de gauche ne suffit pas, le groupe droit commence sur la rangée suivante et s’aligne sur son bord droit. Les commandes et leurs actions gardent leur ordre.

## Vérification native après build

Le bundle diagnostique `2d0c0520dd8d22751ed2f411a44e3be18adbb04c7751521d994d68db93d494bd` a été compilé par `Build-AgentUpdate.mjs --diagnostics`; SHA-256 de l’exécutable : `557B53880A636855CAF83F937F5515CF87730A6AF90646B34FDFC3ECCBE7B465`. Le build se termine sans erreur avec 60 avertissements Rust. Le raccourci Windows n’a pas été activé.

Les captures sont les sorties framebuffer natives de `--gui-snapshot editing-studio-timeline`, sur un profil temporaire isolé et une fixture synthétique. Elles vérifient la géométrie egui après compilation; elles ne chargent pas le projet réel de la capture de départ.

| Capture | Résultat visible | SHA-256 |
|---|---|---|
| [1280 × 820](post-build/final-editing-studio-timeline-1280x820.png) | Une seule rangée; groupe droit aligné au bord droit, séparé du groupe gauche. | `09C59084DF3A09B232520A5068D779C78AAD2F65D3BFFB46F48FD49B29AB87A7` |
| [980 × 680](post-build/final-editing-studio-timeline-980x680.png) | Le groupe droit passe à la rangée suivante et reste aligné à droite; aucun chevauchement ni clipping observé. | `23B71A8076501B058378F41DC3EE2B54668F736243F869154CB35DA1C0F375DE` |

`rustfmt --edition 2024 --check --config skip_children=true` sur le fichier modifié et `git diff --check` sur les fichiers concernés passent. Aucun test automatisé ni clic de commande n’a été lancé; les captures vérifient le rendu, pas les interactions.
