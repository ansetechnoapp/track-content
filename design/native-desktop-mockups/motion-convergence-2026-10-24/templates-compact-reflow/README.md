# Motion Templates natif — repli compact

## Objectif et statut

Écran visé : `module:motion` → **Templates vidéo · 123** avec le dock droit ouvert et le panneau Motion réduit. Cette tranche améliore le choix du template, les réglages, le storyboard et la lecture du précontrôle à largeur compacte.

**Implémentation présente et compilée.** Le dernier bundle est `6f7501ca0c3fa7983458b2d417c6d28f5a19344c6b38d4a2db15af1f15679b54`, SHA-256 exécutable `f7a214852b6a048831fc4cc360674da7dfa4b0a8587ba00e4b7aa0c421b09d8b`, 47 avertissements. La capture récente est issue du bundle précédent `e5f35c4d…` à environ 790 pt; les trois captures à 420 pt sont historiques et issues de `91d58d…`. Aucune fenêtre n’a été rouverte sur le dernier bundle. Cela ne prouve ni le layout final en fenêtre ni la parité Motion complète.

## État de référence et préservation des données

- Projet affiché : **Une minute pour commencer**; `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`.
- Brouillon actif : `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705`.
- État réel : **Récit chronologique · images manuelles**, 30 s, 9:16, 2 images/s, sous-titre activé mais vide, 60 emplacements et aucune image fournie.
- Aucun slot, média ou réglage du projet n’a été modifié; seules le mode d’écran et les positions de défilement ont changé.
- Les baselines d’avant changement et leurs empreintes sont conservées dans [capture-metadata.json](capture-metadata.json).

## Changements implémentés

- Sous 760 pt, les contrôles du catalogue se réorganisent en compact. Les deux collections secondaires partagent une ligne sous le choix principal. L’éditeur garde ses deux sections empilées jusqu’à 1040 pt pour éviter un storyboard trop étroit; les commandes de slot se replient aussi dans une colonne de moins de 600 pt.
- Les groupes **Réglages de production** et **Storyboard** s’empilent dans le layout étroit. Les contrôles du storyboard et les commandes de chaque slot passent sur plusieurs lignes lorsque l’espace l’exige; les libellés média longs s’enveloppent.
- Le précontrôle calcule la cible selon le mode : vidéo de fond validée → zéro image exigée; **Images fournies** → nombre d’images fournies; cadence fixe → durée × cadence du catalogue (2 images/s actuellement). Le manifeste conserve son contrat web distinct.
- Le résumé UI indique « images fournies · durée répartie », « fond vidéo fourni · images facultatives » ou la cible en cadence fixe selon l’état courant.

## Captures post-build

Les trois PNG historiques viennent du framebuffer egui du bundle `91d58ddfc9d3ec839f14d120c512601322babdfd7397ec29088c52461901a1cf`, exécutable SHA-256 `9dfbfd472b72a9a6d1783637136362fa64727dd6874f8a3b323021c036dd5528`.

- [Haut — filtres, collections, template et automatisation](post-build/templates-compact-top-bundle-91d58d.png)
- [Réglages et début du storyboard](post-build/templates-compact-editor-bundle-91d58d.png)
- [Slot, précontrôle vide et commandes de sortie](post-build/templates-compact-preflight-bundle-91d58d.png)

Les images ont chacune 1280 × 820 px et leurs empreintes SHA-256 figurent dans [capture-metadata.json](capture-metadata.json). La capture supérieure confirme les trois options de collection sans découpe; les deux options secondaires tiennent maintenant sur la même rangée. La seconde montre les groupes de production et storyboard empilés. La troisième montre les 60 emplacements attendus, zéro image reçue, le précontrôle incomplet et les commandes de demande, manifeste, recette et historique visibles.

La capture la plus récente est [catalogue et début des réglages — bundle e5f35c4d](post-build/templates-compact-wide-bundle-e5f35c4d.png), 1280 × 820, SHA-256 `b9baa391ad760bac403f130e11bd9107b694823e45c22bdb03f62978de91e01e`. Le panneau Motion est estimé à ~790 pt : les filtres et boutons sont lisibles; vidéo de fond et audio passent à la ligne suivante. Les réglages commencent pleine largeur. Le storyboard est sous le viewport; cette image ne prouve pas son état. Ce bundle précède le dernier correctif qui enroule les noms média longs dans la rangée large. Le correctif ne change pas la branche visible à 790 pt, mais le PNG n’est pas une capture du binaire `6f7501ca`.

La [maquette d’état avec média long](proposal/templates-compact-provided-images-stress-proposal.png) demeure une fixture synthétique. Aucun média n’a été importé pour valider en direct **Images fournies**, le bouton conditionnel **Enregistrer copie…**, le retrait d’un slot ou un fond vidéo prêt.

## Vérifications et limites

- `Build-AgentUpdate.mjs --diagnostics` a réussi avec 47 avertissements Rust; aucun test automatisé n’a été lancé.
- `rustfmt --edition 2024 --check native/track-content-desktop/src/app/capcut_motion_templates_ui.rs` et `git diff --check` ciblé passent. La compilation du bundle `6f7501ca` réussit; 47 avertissements Rust restent.
- Le reflow à environ 750 et 780 pt avait montré que deux colonnes coupaient des commandes; le seuil éditeur distinct de 1040 pt découle de ce diagnostic. Le screenshot e5 à ~790 pt montre les contrôles catalogue répartis sur plusieurs lignes et le début de l’éditeur pleine largeur, sans storyboard. Les transitions 760/1040/600 pt, le plein écran et le clavier/focus restent à contrôler. Les champs texte et légendes ont maintenant des IDs egui explicites; le slider de variante et les ComboBox restent sans preuve de focus à travers le changement de conteneur.
- La branche large utilise maintenant une rangée enveloppée et un label qui wrap pour que le nom de média (jusqu’à 180 caractères dans le modèle) ne masque pas les actions. Le build compile cette correction; elle n’a pas été capturée en fenêtre.
- Le framebuffer egui ne capture pas les pixels du panneau enfant CEF; son écran Navigateur ne constitue pas une capture de `/tools` ni une preuve de son fonctionnement.
- Aucun rendu vidéo, export CapCut, import de média, benchmark ou parcours web live n’a été exécuté dans cette tranche.

### Observation locale des processus navigateur

Une seule fenêtre Desktop a été ouverte pour la validation précédente. Elle a restauré six pages CEF; après fermeture normale, le processus `track-content-browser.exe` n’était plus présent. Un relevé post-fermeture a montré huit `chrome-headless-shell.exe` sous deux arbres `node.exe` exécutant `hyperframes.mjs`, commencés avant cette ouverture. Leur origine exacte et l’existence d’un rendu actif ne sont pas établies; ils n’ont pas été arrêtés. Le working set Windows sommé était d’environ 31,1 MiB et le temps CPU cumulé d’environ 29,8 s au moment du relevé; ce n’est ni une RAM physique dédupliquée ni un benchmark. Le dernier build a été fait sans rouvrir l’application.

La liste des écarts qui gardent Motion web en service est dans l’[audit de convergence](../README.md#principaux-écarts-qui-empêchent-de-retirer-motion-web).
