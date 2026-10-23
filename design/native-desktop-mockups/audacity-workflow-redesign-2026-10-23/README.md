# Pipeline audio Audacity — refonte structurelle — 23 octobre 2026

**Statut : disposition implémentée et capturée dans le binaire reconstruit le 23 octobre 2026.** La comparaison ci-dessous met côte à côte les captures live avant et après, panneau droit masqué puis affiché. Les maquettes pré-code restent conservées dans ce dossier.

![Comparaison live avant / après dans le binaire reconstruit, panneau droit masqué et affiché](before-after-postbuild-four-state.png)

Les captures natives pleine taille : [avant, panneau masqué](before-no-right-panel-live.png) · [avant, panneau affiché](before-right-panel-live.png) · [après, panneau masqué](after-live-no-right-panel.png) · [après, panneau affiché](after-live-right-panel.png).

Les premières [maquettes générées avant le code](after-no-right-panel-proposal.png) et leur [comparatif pré-code](before-after-four-state.png) restent archivés pour référence; la planche ci-dessus et les fichiers `after-live-*` sont les preuves du build réel.

## Preuve live avant

Les deux captures ont été prises le 23 octobre 2026 dans la fenêtre Desktop ouverte, après routage vers `module:audio`. `agent-control status` et chaque reçu `snapshot` indiquaient le projet actif **Une minute pour commencer**, `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705` et une fenêtre egui de 1 280 × 820.

| État | Capture | SHA-256 du framebuffer |
|---|---|---|
| Dock droit masqué | [before-no-right-panel-live.png](before-no-right-panel-live.png) | `296bf8c84b787644c1c3e201ded1c3fd300bdadce64222108b75461d9970918d` |
| Dock droit ouvert | [before-right-panel-live.png](before-right-panel-live.png) | `49b7155488011ad6d339ce367a8936d1b3308974409d83c48d8b733e06035bfc` |

Ces images sont des preuves du même état métier. Elles ne sont pas une comparaison de builds : le hash de l’exécutable Desktop n’a pas été conservé par le reçu live. Le snapshot natif couvre le framebuffer egui, pas les pixels de la page CEF; la zone blanche du dock dans les captures ne permet donc pas de conclure ce qui y était chargé.

## Preuve live après implémentation

Après la compilation, le bundle Desktop/CEF [`caebfbb9…`](../../../native/track-content-desktop/target/agent-updates/caebfbb9a2d3e3053d61a950296a1e13a7990ce44916082875c486f527769fc6/bundle.json) a été lancé dans la fenêtre native. Le module `audio`, le projet **Une minute pour commencer**, le `projectId`, le `draftId`, la fenêtre `1 280 × 820` et l’état vide du workflow correspondent aux captures avant. Le reçu `agent-control snapshot` confirme `panel.visible=false` puis `panel.visible=true`.

L’exécutable du bundle a pour SHA-256 `de6dccbeaa71e248b2ea4f410ec8931391ad8361dfa771288b17b1fae1323a01`; le manifeste CEF du bundle a pour SHA-256 `b09d232f36e4b7ff7cb6e37fb5e1fc50c4071b5f4e47c67116fd6f8f02c9a00c`. Les empreintes et les reçus des quatre captures sont dans le [manifeste post-build](post-build-capture-manifest.json). Les images après sont les PNG natifs enregistrés par Desktop, pas des maquettes composées.

Après ces captures, le raccourci du menu Démarrer a été activé vers le bundle standard le plus récent, `fcf1d4c48b1ae2922401023167c704cc0eca9431f2d8d8c8ef21c5f9889a53a6` (SHA-256 `ee1a1bd1deae4e9bf9543255660151b3d9655c0fc389c932885875ec19505b09`, diagnostics désactivés). Les captures restent liées au bundle `caeb…` ci-dessus; les deux bundles ont été compilés depuis cette source de disposition.

Le panneau, sa limite et les contrôles egui sont visibles. L’outil de capture exclut les pixels de la page WebView2/CEF elle-même; sa zone blanche n’est donc pas une preuve du contenu chargé dans le navigateur.

## Propriétaire et état vérifiés

- Routage du module `audio` : [`module_router.rs`](../../../native/track-content-desktop/src/app/module_router.rs#L69).
- Écran et disposition actuelle : [`audacity_ui.rs`](../../../native/track-content-desktop/src/app/audacity_ui.rs#L1239).
- État métier dédié : [`app_state.rs`](../../../native/track-content-desktop/src/app/app_state.rs#L472).
- Actions allowlistées : [`tool_catalog.rs`](../../../native/track-content-desktop/src/tool_catalog.rs#L1082).
- Dock du shell natif : [`shell_ui.rs`](../../../native/track-content-desktop/src/app/shell_ui.rs#L881).

La capture actuelle montre un projet Desktop et un draft CapCut liés, mais aucun fichier `.aup3`, aucune liaison Audacity lue, aucun watcher/run affiché, aucune variante prête et aucune approbation. `3.7.x` est sélectionné. Le message rouge existant est `Le pont des scripts agents ne répond plus.` Les contrôles actifs et désactivés correspondants sont inventoriés dans [la spécification](implementation-spec.md).

## Changements implémentés

1. Déplacer le contexte `Projet Desktop actif` au-dessus du parcours, sur toute la largeur disponible; conserver le titre, le `projectId`, le `draftId CapCut` et `Choisir le projet Desktop…`.
2. Remplacer la grille 2 × 2 par quatre cartes pleine largeur dans l’ordre : **1. Projet Audacity et piste → 2. Surveillance et prises → 3. Écoute et décisions → 4. Ajouter à CapCut**.
3. Ajouter un repère numéroté **non cliquable** au-dessus des cartes. Sa mise en évidence suit les gardes existantes : étape 1 si le fichier/titre/lien n’est pas prêt, étape 2 si aucun run n’est sélectionné, étape 3 si le run sélectionné n’est pas approuvé, étape 4 après approbation. Aucune sélection d’étape n’est persistée.
4. Enrouler les libellés du repère et les rangées de contrôles selon la largeur. Avec le dock ouvert et environ 421 px disponibles, les cartes restent en une colonne; le défilement vertical existant donne accès à l’étape 4 et au contenu bas.
5. Conserver le shell, l’apparence lin/sauge, les libellés métier, les actions, les gardes et les états. Aucun thème, fichier audio, waveform, prise, variante ou résultat simulé n’a été ajouté.

## Revue visuelle et limites

La revue post-build confirme le changement structurel dans les deux états du dock : contexte projet en haut, repère sur une ou deux lignes, puis cartes séquentielles. Avec le dock ouvert, la carte 4 commence sous le pli; le module parent est déjà dans une zone défilante. Les états de contrôle restent ceux du projet capturé (aucun fichier `.aup3`, prise, run ou variante prête).

La compilation du binaire Desktop a réussi avec des avertissements Rust dans plusieurs modules du dépôt. Aucun test n’a été exécuté. Le [rendu reproductible du comparatif natif](render-post-build-comparison.mjs), la [spécification](implementation-spec.md), les [prompts ImageGen de la maquette pré-code](prompts.md), le [manifeste des captures avant](capture-manifest.json) et le [manifeste post-build](post-build-capture-manifest.json) accompagnent les images.
