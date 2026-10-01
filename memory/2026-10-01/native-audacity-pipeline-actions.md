# Actions et résultats du pipeline Audacity natif — 1 octobre 2026

## Faits observés

- Le registre natif Audio contient maintenant 13 commandes allowlistées. Quatre nouvelles commandes lisent les fichiers d’un run, enregistrent une décision humaine, précontrôlent la copie CapCut ciblée et appliquent le résultat.
- Le runner vérifie `projectId`, titre Desktop exact et appartenance du run. Les écritures CapCut relisent aussi la liaison Audacity, le `draftId` CapCut courant et l’égalité des titres Studio/CapCut. Les actions de mutation nécessitent une approbation Desktop fraîche; la CLI directe seule est refusée.
- Le manifeste de sorties est résolu uniquement sous `%LOCALAPPDATA%/TrackContent/Desktop/artifacts/audacity-pipeline`. Taille et SHA-256 sont calculés par Node puis vérifiés de nouveau par la GUI avant toute inscription.
- Dans l’écran Audio, l’utilisateur peut ouvrir une sortie avec l’application Windows associée, copier son chemin, copier le contenu des JSON/SRT ou enregistrer une copie via la boîte de dialogue native.
- À la fin d’une commande Audacity, l’application inscrit l’opération et les artefacts validés dans SQLite. Les identifiants liés au run rendent la réinscription des résultats persistants idempotente; si la mutation a déjà écrit son opération atomiquement dans le runner, la GUI la recharge au lieu de créer un doublon.
- Les backups de l’écriture CapCut sont sous `Desktop/artifacts/audacity-capcut-backups`, pas dans le répertoire d’installation du logiciel.

## Résolution

- Le runner natif utilise les routes loopback authentifiées du service Audacity persistant quand il est actif, afin de conserver l’état du run. La variante et les approbations audio/transcription sont passées par une action confirmée; la copie CapCut conserve le chemin additif sauvegardé, audité et restaurable déjà implémenté.
- Le catalogue expose chacun des rapports de variantes en plus de l’audio, du manifeste, des sous-titres et des cues. L’application refuse de cataloguer un chemin extérieur au stockage Desktop, un nom incohérent, une taille différente ou une empreinte qui ne correspond pas.

## Prévention

- Ne pas déclarer le module complet : l’écoute comparative intégrée, la reprise complète après redémarrage, le test sur copie réelle de projet CapCut, l’essai Audacity réel et l’installation de ce nouveau code restent à faire.
- Les journaux qui ne contiennent pas un JSON de résultat valide sont enregistrés comme échec visible. Les erreurs d’inscription SQLite ne sont pas masquées.
- Les sauvegardes d’un logiciel installé doivent vivre dans les données utilisateur et survivre à la désinstallation.

## Validation

- `pnpm exec node --test tests/audacity-native-runner.test.mjs tests/audacity-pipeline.test.mjs tests/audacity-pipeline-contract.test.mjs tests/agent-script-manager-contract.test.mjs` : 47/47 réussis, couvrant le parseur fermé, les liaisons/draftId exacts, les approbations, les chemins d’artefacts et les gardes d’accès direct CLI.
- `pnpm run scripts:doctor` : registre valide, 72 scripts agents, 5 raccourcis et 60 commandes pnpm.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --locked --quiet` : 74/74 tests Rust réussis après les changements de GUI et d’inscription SQLite.
- `node --check` a réussi sur le runner, le service, le service d’écriture et les tests Audacity.

## Limites

- Aucun projet Audacity réel n’a été utilisé; aucun son n’a été écouté par un utilisateur pendant le test.
- Aucun brouillon CapCut réel ou copie de brouillon n’a été modifié.
- Le paquet 0.1.0 installé en smoke-test précède ces modifications; l’installateur n’a pas été reconstruit et testé avec le code actuel.
- `cargo fmt --check` n’a pas pu s’exécuter : le composant `rustfmt` n’est pas installé pour le toolchain Windows configuré.
