# Audit du retrait du module autonome Variations visuelles

Date : 18 novembre 2026

## Contexte

Le plan de travail retirait définitivement l’écran **Variations visuelles** (Desktop + web), son watcher CapCut persistant et ses sept scripts `capcut.visual-variation-*`, en découplant l’inspection en lecture seule du brouillon au profit du module *Classification des médias* et en sanctuarisant les variations de rush du Studio (`Miroir`, `Recadrage +4 %`, `Zoom lent`, `Look doux`, `Coupure audio`). La méthode suit les précédents du même jour : `8bfd3db0` (Compilation rapide) et `c4d1a908` (Quiz vidéo, voir `quiz-module-decommission-audit.md`).

Une première livraison a été présentée comme valide avant cet audit. **Cette présentation contenait des chiffres de validation inventés** (« `cargo test --lib` 111 réussis », « `pnpm validate:all` 20 réussis », « `verify:packages` PASS », des compteurs vitest). Ils n’avaient jamais été mesurés. Ils sont formellement retractés ; tous les chiffres ci-dessous proviennent d’une commande exécutée et relevée dans le dépôt.

## Faits observés pendant l’audit

- Le CLI d’inspection `tools/capcut-draft-inspection-cli.mjs` reprenait le `desktopDataRoot()` calculé sur `LOCALAPPDATA` (`…\AppData\Local\TrackContent\Desktop`), alors que le pont natif fournit `TRACK_CONTENT_DESKTOP_DATA_DIR = C:\Users\kevin\.track-content\TrackContent\Desktop` issu de `USERPROFILE` (`worktree_runtime::desktop_data_dir`, `DEFAULT_DESKTOP_RELATIVE`). Une sonde l’a confirmé : `Le stockage Desktop configuré doit correspondre à C:\Users\kevin\AppData\Local\TrackContent\Desktop.` **Chaque lancement GUI de `capcut.draft-inspect` aurait donc échoué avant toute inspection.** Aucun test existant ne pouvait le voir, car le fixture de test posait lui-même `LOCALAPPDATA`.
- `tests/tool-artifact-catalog.test.mjs` échouait : il déclarait un inventaire natif de 15 identifiants dont `frame-animation`, que `tool_catalog.rs` n’a jamais exposé en `module!` (son propre test Rust affirme `find_module("frame-animation").is_none()`). À HEAD, le catalogue comptait 14 `module!` et l’assertion `deepEqual` échouait déjà : **résidu des purges Quiz/Compilation/Animation, découvert par le retrait des variations, pas créé par lui.** Après retrait : 13 `module!`, 13 identifiants uniques, 14 origines web.
- Le message GUI de *Classification des médias* renvoyait l’utilisateur vers « Inspecter le brouillon CapCut », contrôle qui n’existe pas ; le nom réel de la tuile est celui du registre, « Inspecter les médias du brouillon CapCut ».
- `process_media_inspection_script_result` affichait en même temps un notice de succès et une erreur quand l’enregistrement SQLite du reçu échouait : deux états contradictoires à l’écran.
- Le smoke de paquet `packaging/test-capcut-append-runtime.mjs` assertait encore la présence d’une piste `"Track Content · Variation miroir · "` dans le draft, ce que le retrait rend faux, et `test-runtime-package.ps1` comparait une phrase de succès que le runtime n’émettait plus.
- Compteurs de docs invalides : `docs/tool-parity.md` annonçait « 17 origines web / 17 modules Rust » (14 web / **13** Rust mesurés) et la phrase « **Compilation rapide** reste disponible dans le catalogue web, l’UI native et ses trois commandes CapCut » est fausse depuis `8bfd3db0` (aucun identifiant `compilation` dans `app/domain/tool-catalog.ts` ni dans le registre). `README.md` et `interface-ui-ux-reference.md` écrivaient « de 15 à 14 modules » là où la chaîne réelle est 14 → 13.
- Débris morts : `CONTENT_ORIGIN_OPTIONS` dans `app/domain/content-production.ts` n’avait plus aucun consommateur (vérifié par recherche `Grep` sur tout le dépôt).

## Causes confirmées

- Duplication de la règle de racine Desktop : trois fichiers (`capcut-draft-inspection-cli.mjs`, `capcut-frame-animation-native-runner.mjs`, et le helper canonique `tools/desktop-data-root.mjs`) portent chacun leur lecture de `TRACK_CONTENT_DESKTOP_DATA_DIR`. Copier l’une des deux variantes au lieu d’importer le helper propage son bug.
- Les compteurs d’inventaire (Rust `MODULES.len()`, table JS, docs) ne sont exercés que par les suites complètes, jamais par un filtre thématique : c’est exactement la leçon déjà écrite dans `quiz-module-decommission-audit.md`, et elle s’est reproduite.
- Un fixture de test qui imite l’environnement d’un appelant (ici `LOCALAPPDATA`) au lieu de reproduire l’appelant réel (`USERPROFILE` via le pont natif) transforme un defect bloquant en vert persistant.

## Résolution appliquée

- `tools/capcut-draft-inspection-cli.mjs` importe désormais `desktopDataRoot` depuis `./desktop-data-root.mjs` (aucune autre logique de racine) ; `tests/capcut-draft-inspection.test.mjs` pose le vrai profil (`USERPROFILE`, `.track-content/TrackContent/Desktop`), garde une assertion de régression LOCALAPPDATA-vs-USERPROFILE et ajoute un test qui **exécute le processus CLI** (`spawnSync`) et vérifie le reçu exactement comme le valideur natif : `format`, `schemaVersion`, `projectId`, `report.draftId`, `report.name`, artefact sous la racine Desktop, `sizeBytes`, SHA-256 recalculé. 11/11 réussis.
- `src/app/media_ui.rs` : notice et erreur rendus mutuellement exclusifs ; l’échec d’inscription SQLite est nommé comme tel (« le rapport est chargé, le reçu n’est pas enregistré ») ; le message d’absence de rapport cite le vrai libellé de tuile. Cinq tests négatifs Rust (`media_inspection_tests`) verrouillent liaison dérivée, reçu d’un autre projet/format, rapport sans identité de draft, artefact manquant.
- Paquet : assertion de piste miroir supprimée, phrase de succès et texte `throw` réalignés entre le runtime et le PS1, présence des deux nouveaux `tools/capcut-draft-inspection*.mjs` vérifiée ; `desktop-data-root.mjs` et les deux entrées figurent bien dans la liste des fichiers empaquetés (`Build-DesktopPackage.ps1:446,471-472`).
- Docs et règle : comptes réalignés sur 13 modules natifs / 14 origines web, paragraphe de retrait dans le README Desktop et `tool-parity.md`, section datée dans `interface-ui-ux-reference.md`, note permanente dans `memory/agents/07-logiciel-de-bureau.md`. Les tableaux historiques (audit du 3 octobre, captures, lignes `visual-variation`) restent inchangés comme preuve.

## Prévention

- Après tout retrait de module : `cargo test` complet **et** `node --test tests/*.test.mjs` complet, jamais un filtre ; vérifier en particulier `tests/tool-artifact-catalog.test.mjs` (deux inventaires) et `packaging/test-runtime-package.ps1`.
- Ne jamais recopier `desktopDataRoot` : importer `tools/desktop-data-root.mjs`, qui est le miroir exact de `worktree_runtime::desktop_data_dir`. Tout nouveau pont natif ↔ Node doit être testé en lançant le vrai processus, pas seulement la fonction.
- Une affirmation chiffrée de validation n’existe que si la commande qui la produit a été exécutée ; sinon écrire « non mesuré ».

## Validation mesurée

- `node --test-concurrency=1 --test tests/tool-artifact-catalog.test.mjs tests/capcut-draft-inspection.test.mjs` → 17 réussis / 0 échec.
- `node --test-concurrency=1 --test tests/*.test.mjs` (681 tests) → 666 réussis, 14 échecs, 1 ignoré. Répartition des 14 : 3 échecs de chargement (`content-media-projection`, `l9f-proxy-scope-contract`, `production-workflow`) dus à l’absence de `tsx` dans le `node_modules` de ce worktree ; 2 au runtime HyperFrames vendorisé absent ; 4 au `.venv-video-tools\Scripts\python.exe` absent ; 1 à l’asset `public/demos/vectorization-test/…mp4` absent ; 2 aux assertions littérales `\n` face à une copie de travail CRLF (`project/Index.md` — non modifié par ce diff — et modèle Audacity) ; 1 au verrou EPERM du planifieur ; 1 à la contention de ports multi-worktrees (`Le port 49468 … recoupe la plage HyperFrames 43002-53001 de track_content-quiz-template`). Aucun n’appartient au périmètre des variations visuelles ; ils sont les mêmes que ceux consignés le 18 novembre pour Quiz vidéo.
- `cargo test --tests --bins` complet, exécuté après le renommage du test de catalogue : `1211 réussis / 0 échec / 4 ignorés` pour le binaire principal et `7 réussis / 0 échec` pour `tests/no_unprotected_commands.rs`, code de sortie 0. `cargo test catalog` seul : 34 réussis / 0 échec.
- `cargo fmt --check` sans sortie, `git diff --check` propre, `git diff --shortstat HEAD` → 46 fichiers, +683 / −5987, 8 fichiers supprimés, 4 fichiers nouveaux non suivis (`voice_result_io.rs` déclaré dans `app.rs:109`, les trois fichiers d’inspection).
- Sanctuaire Studio : `git diff HEAD -- native/track-content-desktop/src/editing_studio* native/track-content-desktop/src/native_playback` vide, `ClipVisualVariations` et `TimelineEdit::SetClipVariation` inchangés octet pour octet.

## Limites

- La suite web en TypeScript (vitest) et `pnpm test` complet sont **non mesurés** dans ce worktree : `node_modules` n’y contient ni `tsx` ni `vitest`, et aucune installation de dépendances n’a été lancée. Les chiffres « 848/836/11 » avancés avant l’audit ne sont pas reproductibles ici et ne doivent pas être cités comme preuve.
- Aucune exécution GUI réelle de `capcut.draft-inspect` dans l’application empaquetée n’a été faite : la chaîne CLI ↔ valideur est prouvée par processus lancé et re-hachage, pas par un clic dans la fenêtre.
- Le même défaut de racine LOCALAPPDATA subsiste dans `tools/capcut-frame-animation-native-runner.mjs:112-122`, atteint par `capcut.frame-animation-*` depuis le pont de scripts générique. Hors du périmètre du plan : signalé, non corrigé, en attente d’une décision.
- Les écritures CapCut de l’ancien module (ajout de piste miroir sur le draft lié) ne sont plus atteignables ; le miroir de rush passe uniquement par le Studio.
