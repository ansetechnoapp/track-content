# Décommissionnement du module autonome Quiz vidéo au profit du Studio

Date : 18 novembre 2026

## Contexte

Le cahier des charges retirait l’écran **Quiz vidéo** (Desktop + web) et sa chaîne de rendu autonome, en gardant intact le parcours Studio (`editing_studio/`, `editing_studio_quiz_ui.rs`, `native_playback/engine/quiz_painter.rs`, `composition-renderer.js`) et les données `quiz_video.rs` dont le Studio dépend (`Draft`, `Country`, `Template`, constantes 5..=15 s). La méthode suit le précédent du commit `8bfd3db0` (retrait de Compilation rapide) : nettoyage du câblage courant, notes datées dans les docs, conservation des preuves historiques.

## Faits observés pendant l’audit

- `cargo test --bin track-content-desktop quiz` passait 33/33 alors que la suite complète échouait : `tool_catalog::tests::catalog_covers_all_sixteen_tools_and_reference_pages` affirmait encore `MODULES.len() == 16` avec un catalogue de 15 modules. Le filtre de test demandé par le cahier des charges ne couvrait pas cette assertion.
- `tests/tools-cockpit-contract.test.mjs` affirmait 16 entrées dans `TOOL_OPTION_DETAILS` ; le bloc en publie 15 depuis le retrait de `quiz-video`, dans l’ordre exact de `TOOL_IDS`.
- `packaging/test-runtime-package.ps1` bouclait encore sur `@('dynamic-text', 'quiz-video')` et lançait `tool quiz-video` contre le binaire installé, ce qui ne peut plus réussir depuis la suppression de l’entrée de catalogue.
- `agent_cli.rs` publiait encore dans `print_help` la ligne « Quiz-video requests use schema_version: 1, … » alors que le schéma et le handler CLI avaient été supprimés ; le précédent Compilation ne laisse aucune ligne analogue.
- La suppression de `app/quiz_video_ui.rs` a laissé `ui_theme::media_preview` sans appelant compilé (`app/dynamic_text_ui.rs` n’est déclaré dans aucune arborescence de modules), ce qui faisait échouer la porte « zéro avertissement ».
- La suite Node complète (854 tests) termine avec 11 échecs, dont aucun ne porte sur le quiz ; leurs fichiers sujets sont soit hors du diff, soit dépendants de l’environnement.

## Causes confirmées

- Compteurs codés en dur dans les tests du catalogue : le retrait d’un module change deux invariants (taille du catalogue et nombre d’étiquettes d’interface) que seul le test complet exerce.
- Le harnais de paquet installable valide les identifiants de modules exposés par la CLI ; il n’est exécuté par aucune porte locale, donc le résidu y était invisible.
- `#[allow(dead_code)]` est la convention déjà employée ailleurs dans le crate pour un helper partagé par un fichier non branché ; le supprimer aurait détruit une capacité destinée à Texte dynamique.
- Les 11 échecs Node se répartissent en trois causes indépendantes du changement : assertions littérales `\n` face à un espace de travail CRLF (`project/Index.md` et modèle Audacity portent `\r\n` dans la copie de travail, le blob Git est LF), outils absents de la machine (`.venv-video-tools\Scripts\python.exe` ENOENT, asset généré `public/demos/vectorization-test/…` absent), et contention multi-worktrees (garde de port d’`tools/worktree-runtime.mjs` contre la plage HyperFrames du worktree `track_content-ressources-timeline`, chemin de stockage Desktop dans un dossier temporaire, verrou EPERM du planifieur, délai d’ouverture de port Audacity qui passe 13/13 en isolation).

## Résolution appliquée

- Écran natif : `app/quiz_video_ui.rs` (1 389 lignes), champ `QuizVideoUiState`, branche de routage et appel de synchronisation d’intrants supprimés ; `app_state.rs` garde le diagnostic Studio `crate::quiz_video::Draft::for_country("ghana")`.
- CLI et automatisation : `agent_cli/quiz_video.rs`, deux bras de dispatch, la ligne d’aide et le schéma `quiz-video-request.v1.schema.json` retirés ; les scripts `quiz-video.preflight` / `quiz-video.render`, le runner Desktop et son test, et les deux scripts `package.json` supprimés. Les commandes Studio `editing-studio quiz apply` et `editing-studio template apply/list` restent en place.
- Web : workspace React, `quiz-slice`, domaine `quiz-video.ts` et `quiz-video-hyperframes/`, route API, endpoint RTK, sélecteurs `.quiz-video-*` et points d’accrochage du cockpit retirés ; `TOOL_IDS` et `TOOL_OPTION_DETAILS` à 15 entrées.
- `quiz_video.rs` réduit de 834 à 209 lignes : uniquement `VERSION`, constantes de durée, `Country`/`COUNTRIES`, `Template`/`TEMPLATES`, `Draft` et ses accesseurs, `get_country`, `get_template`, `iso_timestamp_now` et le test des gabarits ; les wrappers d’export/render isolés (`save_outputs`, `save_rendered_artifact`, `timeline`) sont sortis.
- `ui_theme::media_preview` marqué `#[allow(dead_code)]` avec la raison en une ligne, dans le style d’`editing_studio_theme.rs`.
- Compteurs de tests alignés : `catalog_covers_all_fifteen_tools_and_reference_pages` attend 15 modules et 15 identifiants uniques, avec un garde supplémentaire `find_module("quiz-video").is_none()` ; `tools-cockpit-contract` attend 15 étiquettes ; la boucle du paquet installable ne garde que `dynamic-text`.
- Docs : section datée « Retrait du module autonome Quiz vidéo — 18 novembre 2026 » dans `interface-ui-ux-reference.md`, note datée quiz dans `packaging-validation.md`, en-tête quiz dans `tool-parity.md`, paragraphe Studio dans le README Desktop, section « Créer et rendre un Quiz dans le Studio de montage » dans `tools/video-production/README.md`, et règle permanente dans `memory/agents/07-logiciel-de-bureau.md`. Les tableaux d’audit et captures antérieurs restent inchangés comme preuve historique, y compris l’allowlist d’import `quiz-video` de `migration.rs`.

## Prévention

- Après le retrait d’un module du catalogue, exécuter `cargo test --bin track-content-desktop` complet, jamais le seul filtre thématique : les compteurs `MODULES.len()` et `ids.len()` ne sont exercés que par le test intégral.
- Vérifier aussi les compteurs d’étiquettes côté web (`tools-cockpit-contract`) et la liste des modules testés par `packaging/test-runtime-package.ps1`, que aucune porte locale n’exécute.
- Rechercher l’identifiant et son aide dans les trois surfaces à chaque decommissionnement : catalogue, `print_help` de la CLI, registres de scripts/`package.json`.
- Un appelant unique supprimé peut créer un avertissement de code mort ailleurs : courir `cargo check --tests` (0 avertissement) avant de déclarer la porte franchie.
- Dans cet espace de travail, Git a `core.autocrlf` actif : les blobs sont LF, la copie de travail CRLF. Les tests qui comparent des littéraux `\n` à un fichier source échouent pour cette seule raison ; comparer le blob `git show HEAD:<chemin>` avant de conclure à une régression.

## Validation

- Sanctuaire : `git diff HEAD --stat -- native/track-content-desktop/src/editing_studio native/track-content-desktop/src/app/editing_studio_quiz_ui.rs` ne renvoie aucune ligne — `quiz_painter.rs`, `composition-renderer.js` et l’UI Quiz du Studio sont octet pour octet inchangés.
- `cargo check --tests` : 0 avertissement, 0 erreur. `cargo fmt --check` et `git diff --check` : réussis.
- `cargo test --bin track-content-desktop quiz` : 33 réussis. `cargo test --bin track-content-desktop` (suite complète) : 1 157 réussis, 0 échec, 4 ignorés.
- Contrats du cahier des charges : `node --test tests/quiz-composition-contract.test.mjs tools/studio-composition-render.test.mjs` → 49 réussis ; suite Node ciblée précédente (quiz, motion-story, agent-script-manager, tool-artifact-catalog, persistance locale, cache, cycle de vie Desktop) → 93 réussis ; `tests/tools-cockpit-contract.test.mjs` → 9 réussis.
- Suite Node complète `node --test-concurrency=1 --import tsx/esm --test tests/*.test.mjs tests/*.test.ts` : 854 tests, 842 réussis, 11 échecs, 1 ignoré — les 11 échecs classés environnementaux ci-dessus ; `tests/audacity-native-runner.test.mjs` repasse 13/13 isolé.
- `pnpm run typecheck` (tsc --noEmit) : aucune diagnostic. ESLint sur les fichiers web modifiés : aucun avertissement.
- Empreinte : 57 fichiers suivis touchés, +53 / −3 871 lignes, dont 16 fichiers supprimés. `tools/tool-artifact-service.mjs` conserve 15 identifiants côté écriture ; les artefacts et opérations déjà stockés sous `quiz-video` ne sont pas effacés.
- Balayage des résidus sur les surfaces actives (`app/`, `tools/`, `tests/`, `native/track-content-desktop/src|packaging|schemas`, `package.json`) : trois occurrences seules, toutes voulues — l’allowlist d’import historique `migration.rs:391`, le garde négatif `tool_catalog.rs:1074` et la phrase d’explication de `tools/video-production/README.md`.
- Deux affirmations documentaires écrites pendant l’implémentation étaient fausses et ont été corrigées : le panneau Studio « Quiz » ne lit pas `crate::quiz_video::TEMPLATES` mais le manifeste groupé `quiz-scanner-dynamic` (catégorie `quiz`), et le clip déposé porte un `crate::quiz_video::Draft`. README Desktop et `tools/video-production/README.md` reflètent maintenant `editing_studio_quiz_ui.rs:55-63` et `composition.rs:387`.
- Aucune porte ne contrôle les compteurs déjà corrigés : `project/Index.md` reste à 18/17 identifiants et modules « historiques » dans le README Desktop, formulation antérieure à ce retrait et non modifiée, donc déjà imprécise avant le changement.

## Limites

- Le contrôle visuel demandé (barre latérale Outils sans « Quiz vidéo », onglet Studio conservé) est prouvé par les données de catalogue et la structure d’itération, non par une capture : aucune fenêtre Desktop ni page web live n’a été lancée dans cette session.
- Le harnais de paquet `test-runtime-package.ps1` n’a pas été exécuté de bout en bout (il exige un ZIP installé) ; seul son correctif de syntaxe est validé par l’analyseur PowerShell.
- Les 11 échecs Node restent des échecs de cette machine : ils sont expliqués et reproductibles hors de mon diff, mais aucune exécution de référence à `HEAD` n’a été lancée pour les quantifier individuellement.
