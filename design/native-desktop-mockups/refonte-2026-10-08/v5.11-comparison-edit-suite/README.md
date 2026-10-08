# v5.11 — Atelier de comparaison

La page native « Assembler Vidéo A + Vidéo B » est reconstruite en quatre espaces lisibles : sources, séquence, données et récit, puis contrôle CapCut et résultats. Une cinquième image présente la garde projectless. Les onglets sont une proposition de regroupement des sections déjà présentes dans le code; ils ne sont pas encore des contrôles implémentés.

Les captures de build actuel et les empreintes des cinq propositions figurent dans le [manifeste v5.11](../observations/build-current/module-comparison-current-v511-manifest.json). La correspondance des champs, actions et écarts est dans [implementation-notes.md](implementation-notes.md).

![Sources A et B, fiche active de diagnostic sans média](native/comparison-sources-active.png)

![Structure de la timeline par défaut](native/comparison-sequence-active.png)

![Données comparatives, récit, audio et intro motion](native/comparison-story-active.png)

![Précontrôle local, exports et commandes CapCut](native/comparison-control-active.png)

![Garde sans projet](native/comparison-needs-project.png)

La fixture `gui-fixture` / `GUI-FIXTURE-DRAFT` ne contient aucune vidéo, audio, intro, mesure, préflight CapCut, export ou opération. La timeline de 18 segments et 61 secondes est toutefois la timeline structurelle réellement générée par `Draft::default()`. La maquette ne crée aucun média et ne prétend pas que le préflight CapCut a réussi. Aucun code Rust ou React n’a été modifié.
