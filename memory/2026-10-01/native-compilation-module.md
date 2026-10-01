# Module Compilation rapide natif — 1 octobre 2026

## Faits observés

- `/tools?tool=compilation` propose trois modèles, les durées de 15/30/45/60 secondes, le choix de vidéos CapCut lisibles, un titre de copie et la sauvegarde d’un modèle utilisateur.
- Le service partagé `tools/capcut-compilation-service.mjs` rangeait les jobs sous `work/` et construisait la timeline avec `tracks = [track]`, ce qui retirait les autres pistes dans la copie. Le navigateur web conserve son ancien parcours; le nouveau mode Desktop doit utiliser `%LOCALAPPDATA%\TrackContent\Desktop`.
- Le service produit une copie CapCut via `cloneSpeechCapcutProject`, qui exige déjà CapCut fermé et sauvegarde `root_meta_info.json`.
- Les cartes de modèle du web appliquent le choix `transition` à leur aperçu; le moteur de compilation suit le rythme et la durée des plans. La valeur de transition ne crée pas une transition CapCut dans la timeline.

## Cause confirmée

Le catalogue natif n’exposait la Compilation que comme inventaire. Le chemin du job était rattaché au répertoire de travail du dépôt, la CLI agent n’avait aucune commande dédiée et aucune opération Compilation n’était enregistrée dans la bibliothèque Desktop. La routine de génération remplaçait aussi la collection de pistes de la copie par la seule piste Compilation.

## Résolution

- Ajouté `tools/capcut-compilation-native-runner.mjs` avec des options fermées `inspect`, `preflight` et `run`; il vérifie la base SQLite en lecture seule, le `projectId`/`draftId` exact, l’égalité des titres, les médias choisis, CapCut fermé, les ressources partagées et l’espace sur les volumes Desktop et CapCut.
- Adapté le stockage des jobs à `TRACK_CONTENT_DESKTOP_DATA_DIR`, et déplacé les sauvegardes temporaires de métadonnées CapCut du parcours natif sous les données Desktop.
- Modifié la timeline produite dans la copie : les pistes, matériaux audio/texte et réglages de canevas source sont conservés; une nouvelle piste vidéo de compilation est ajoutée après les pistes vidéo existantes et placée après la durée de la timeline source. Le titre choisi est inscrit dans la timeline.
- Ajouté un index de job Desktop mis à jour aux étapes du service; l’écran egui relit cette progression sans attendre les journaux du processus agent.
- L’écran natif permet l’inspection, la sélection/réorganisation explicite des médias, l’édition des réglages des templates, le modèle personnalisé, la durée et le titre; il exige un précontrôle récent et la confirmation Desktop avant l’exécution. Le résultat n’altère pas automatiquement la liaison active.
- Les reçus et rapports JSON sont hachés, enregistrés dans SQLite avec l’opération, consultables/copiables/exportables depuis l’écran. L’annulation dédiée transmet un signal au runner; le job marque l’annulation et nettoie la copie avant de finir.
- Ajoutés les scripts `capcut.compilation-inspect`, `capcut.compilation-preflight`, `capcut.compilation-run`, la commande `pnpm run capcut:compilation`, la documentation vidéo et la fiche native.

## Prévention

- Ne jamais faire accepter au runner un shell libre ou un `draftId` autre que la liaison persistante du projet natif.
- Avant l’écriture, revalider CapCut fermé, le titre exact, le bail `capcut-write` et l’espace estimé; ne pas supprimer les pistes dans la copie.
- Garder l’original CapCut inchangé et vérifier l’égalité exacte de ses pistes dans la copie, l’empreinte de la source et la synchronisation des miroirs.
- Enregistrer le résultat avant de le présenter comme terminé; toute erreur de reçu ou de persistance reste visible dans l’opération.
- Maintenir le statut de parité partielle tant que la validation sur une vraie copie, la distribution sans dépôt et l’installateur utilisateur ne sont pas réussis.

## Validation réalisée

- `node --check` sur le runner, le service Compilation, le registre et les processus scripts : réussis.
- `node --test tests/capcut-compilation-native-runner.test.mjs tests/capcut-compilation-contract.test.mjs tests/agent-script-manager-contract.test.mjs tests/local-runtime.test.mjs` : 15/15 réussis. Les fixtures confirment les arguments fermés, les liens exacts, les durées et la conservation des pistes, médias, canevas et réglages source.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 47/47 réussis.
- `pnpm run capcut:compilation -- show capcut.compilation-inspect` : le script natif est résolu par la CLI allowlistée.
- `pnpm run scripts:doctor` : catalogue valide, 51 scripts, 5 raccourcis et 56 commandes pnpm.
- Typecheck de l’application web exécuté avant les derniers ajustements au runner de processus; le runner concerné a ensuite passé son test d’annulation par marqueur.

## Limites

Aucune écriture n’a été exécutée sur le brouillon CapCut de l’utilisateur. Le moteur copie les réglages `transition` pour la configuration du modèle, mais n’insère pas d’effet de transition propriétaire CapCut, comme dans le parcours web d’origine. Le lecteur vidéo intégré, l’essai CapCut sur copie réelle, l’installation sur compte Windows sans dépôt et l’installateur restent à faire; `/tools` reste disponible pendant la transition.
