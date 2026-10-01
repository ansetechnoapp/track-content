# Référence initiale de la surveillance Audacity — 1 octobre 2026

## Faits observés

- `configureAudacityWatcher()` sauvegardait la nouvelle surveillance avec `snapshot: null` lorsque c’était la première activation.
- `scanWatcher()` interprète une fin de piste supérieure à `previousSnapshot.selectedTrackEndSeconds`; avec la valeur de repli `-1`, la piste complète existante pouvait être prise pour une nouvelle prise après le premier changement du fichier.

## Cause confirmée

L’activation enregistrait l’empreinte du fichier, mais omettait de capturer l’état initial de la piste choisie. La détection a besoin du temps de fin courant comme référence de départ.

## Résolution

- Ajout de `createInitialTrackSnapshot()` à partir de la piste déjà inspectée pendant la configuration.
- Le watcher garde l’empreinte et la fin courante de cette piste avant d’écouter les changements suivants. Une reprise d’une surveillance existante conserve son snapshot valide.
- Ajout d’un test qui contrôle les valeurs du snapshot et refuse une piste absente.

## Prévention

Toute activation ou reconfiguration d’un watcher Audacity doit prendre son état de départ depuis l’inspection courante avant d’activer la détection. Ne jamais interpréter l’absence de snapshot comme une piste vide.

## Validation

- `pnpm exec node --test tests/audacity-pipeline.test.mjs tests/audacity-pipeline-contract.test.mjs` : 22/22 réussis.
- `node --check` via `pnpm exec` pour le service, le serveur et le test : réussite.
- `git diff --check` sur les fichiers touchés : réussite; seuls les avertissements LF/CRLF de Git subsistent.

## Limites

Le test couvre la construction du snapshot, pas une session Audacity réelle ni un watcher natif persistant. La surveillance Desktop, les traitements, leur présentation GUI et leur application à CapCut restent à implémenter.
