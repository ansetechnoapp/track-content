# Réforme du système de scripts, gouvernance et macros natives `editing-studio pipeline`

- **Date :** 2026-12-25
- **Faits observés :**
  - `tools/agent-script-registry.mjs` atteignait 191 Ko (2 946 lignes) dans un seul fichier.
  - Trois scripts de gestion de dossiers et `package.json` (`project:dossiers`) dépendaient encore de `bun` alors que Node `v22.24.0` importe nativement `./app/domain/content-production.ts` et qu'aucun module `bun:*` n'était utilisé.
  - Plusieurs scripts FFmpeg sous `tools/` conservaient un bridage explicite à 2 threads (`-threads 2`, `-threads:v 2`, `-filter_threads 2`, `-filter_complex_threads 2`), et `tools/worktree-runtime.mjs` ré-exécutait `git worktree list` sans cache par processus.
  - Les boucles de polling IPC Rust (`agent_scripts.rs` et `ui_bridge/scripts.rs`) utilisaient des délais fixes (300 ms et 8 ms même au repos).
  - Un seul hook `PreToolUse` (`enforce-max-cpu.mjs`) était actif sous `.agents/hooks.json`, sans garde-fou sur les contournements de montage.
  - Les orchestrateurs visuels ne proposaient que `plan-route` (chaînes texte), et aucune macro Rust native ne regroupait diagnostic, auto-animation par lot des images fixes, revue pilote planche-contact et porte finale.
- **Décisions et changements livrés :**
  1. **Performance :** cache en mémoire dans `tools/worktree-runtime.mjs`, helper `resolveFfmpegThreads` dans `tools/ffmpeg-capabilities.mjs`, retrait des bridages 2 threads dans 6 scripts FFmpeg (`studio-render.mjs`, `media-research-review.mjs`, `opentoonz-webm-encoder.mjs`, `compose-overlay-preview.mjs`, `render-overlay-illustrations.mjs`, `video-render-server.mjs`), backoff 25 → 250 ms dans `agent_scripts.rs` et sleep adaptatif 50 ms / 4 ms dans `ui_bridge/scripts.rs`. Les poids d'admission `resources.cpuThreads` du scheduler sont préservés intentionnellement pour conserver le parallélisme multi-agents et les contrats de test.
  2. **Consolidation runtime & modularisation :** retrait de `bun` (`project-dossier-manager.mjs`, `project-dossier-server.mjs`, `package.json`, registre) ; découpage sans perte de `tools/agent-script-registry.mjs` (façade 8,1 Ko) vers `tools/registry/` (`dsl.mjs` + 5 modules de domaine tous < 50 Ko) ; marquage `legacy: true` des entrées historiques et flag `--active-only` / `--exclude-legacy` dans `agent-script-manager.mjs` ; paramètre `scriptPath` optionnel sur `video.ambient-bed-generate`.
  3. **Exécution multi-sources :** export programmatique `searchArchiveMedia` / `toManifestAsset` dans `tools/media-archive-search.mjs`, ajout de `executeRoutingPlan` et du sous-verbe CLI `execute-route` dans `tools/script-visuals-orchestrator.mjs`, entrée registre `video.script-visuals-execute-route`.
  4. **Macros Rust natives & gouvernance :** nouveau module `native/track-content-desktop/src/agent_cli/editing_studio/pipeline.rs` (`capabilities`, `status`, `animate-stills`, `pilot-review`, `delivery-gate`), raccordé dans `editing_studio.rs`, `agent_cli/mod.rs`, `agent-capabilities.v1.schema.json` et `catalog_cli_studio_ext.rs` ; gouvernance explicite renforcée dans `tool_governance.rs` incluant le scan strict de `tools/registry/`.
  5. **Garde-fou `PreToolUse` :** ajout de `.agents/hooks/enforce-montage-workflows.mjs` dans `.agents/hooks.json` (refus protojson de `npm`, `remotion`/`hyperframes render`, scripts retirés, écriture de binaires média dans `project/<id>/production/`, et scripts sauvages hors `production/code/`).
- **Prévention :** toute nouvelle recherche sans clé passe par `execute-route`, toute nouvelle règle d'animation par lot passe par `editing-studio pipeline animate-stills`, et tout nouveau sous-module de `tools/registry/` doit être déclaré dans `tool_governance.rs`.
- **Validation :**
  - **Modularité :** `tools/agent-script-registry.mjs` ramené à **8,1 Ko** (façade) + 6 modules sous `tools/registry/` (tous ≤ 49,2 Ko : `dsl.mjs` 0,4 Ko, `diagnostics-and-media.mjs` 27,2 Ko, `projects-and-studio.mjs` 27,4 Ko, `motion-and-canvas.mjs` 35,6 Ko, `capcut-and-legacy.mjs` 44,7 Ko, `audio-and-speech.mjs` 49,2 Ko) ; `pipeline.rs` **37,1 Ko**. Découpage vérifié sans perte sur les 117 entrées initiales + 1 nouvelle (`video.script-visuals-execute-route`).
  - **Node (15 fichiers, 89 tests) :** **87/89 PASS** (tous les tests impactés passent, dont `enforce-montage-workflows-hook`, `script-visuals-orchestrator-and-flow`, `fixed-hyperframes-compositions`, `voice-flow-contract`, `voice-narration-agent-contract`, `studio-local-tools`, `resource-scheduler-inheritance`, `vectorize-native-runner`, `speech-native-runner`). Les 2 seuls échecs sont préexistants et hors périmètre : `tests/agent-script-manager-contract.test.mjs:175` (lit `src/app/script_ui.rs` supprimé au Lot E1) et `tests/project-type-view-contract.test.mjs:93` (entrée `00000017` manquante dans `project/Index.md`).
  - **Node CLI :** `node tools/project-dossier-manager.mjs --help` OK sans `bun`, `node tools/agent-script-manager.mjs list --active-only` OK (107 scripts actifs), `plan project.dossier-audit` exécuté avec `node.exe`.
  - **Cargo Clippy (`--workspace --bins --tests -- -D warnings`, 100 % CPU) :** PASS (0 avertissement, 0 erreur).
  - **Tests Rust (`-p tc-agent-cli --lib`) :**
    - `agent_registry` : **37/37 PASS** (dont `zero_isolated_tools_contract`, `agent_full_coverage_contract`, `an_undeclared_registry_module_is_reported`).
    - `pipeline` : **2/2 PASS** (le test unitaire a permis de corriger un bug réel d'off-by-one sur `end_frame` pour respecter `frame_to_us(comp, frame) < duration_us` ; vérifie aussi la levée de `STATIC_IMAGE_FORBIDDEN`, `STATIC_HOLD_TOO_LONG` et `WEAK_HOOK` avec 3 presets distincts consécutifs).
    - `catalog_lists_every_timeline_and_sequence_action` : **1/1 PASS** (validation JSON Schema `agent-capabilities.v1.schema.json`).
  - **Smoke-tests CLI réels (`track-content-desktop.exe --compact`) :**
    - `editing-studio pipeline capabilities` : JSON valide listant les 5 commandes et les 5 presets.
    - `agent resolve --task "animer automatiquement les images fixes de la timeline"` : `cli.editing_studio.pipeline.animate_stills` remonté en **position #1**.
  - **Note de coordination :** `orchestrateur-multi-agents` imposant uniquement `gpt-6-luna (xhigh)`, `Gemini 3.8 Flash (High)` ou `claude Sonnet 5.5 (Medium)` (non exposés dans l'enum `invoke_subagent`), les lots ont été exécutés directement sans substitution silencieuse de modèle.

## Phase 2 — Suite recommandée (SSOT JSON, moteur Rust natif et `pipeline radio-cut`)

- **Correctifs de fiabilité et tests préexistants :**
  - `native/track-content-desktop/src/ui_bridge/scripts.rs` : `scripts.approve_and_run` transmet désormais l'`approval_id` retourné par `approve` à la requête `run`.
  - `native/track-content-desktop/src/project_coordinator/index_md.rs` : correction de `update_index_for_native_project` pour ne pas écraser `insert_at` par la ligne `## Répertoire par type`, garder `## Dossiers locaux` contigu et ajouter les nouveaux dossiers natifs à `| Non classés |` (avec test unitaire `update_index_keeps_local_table_contiguous_and_adds_unclassified_type_entry`).
  - `project/Index.md` : suppression de la ligne vide entre `00000016` et `00000017`, ajout de la ligne vide avant `## Répertoire par type` et ajout de `[00000017]`..`[00000020]` dans `| Non classés |`.
  - `tests/agent-script-manager-contract.test.mjs` : migration des assertions vers `ui_bridge/scripts.rs` et `AgentScriptsInspector.svelte` (UI v2).
- **SSOT JSON déclaratif (`tools/registry/*.json`) :**
  - Conversion des 5 modules en JSON déclaratif pur (`diagnostics-and-media.json` 35,1 Ko, `motion-and-canvas.json` 47,6 Ko, `audio-and-speech.json` 67,1 Ko, `projects-and-studio.json` 34,4 Ko, `capcut-and-legacy.json` 60,5 Ko), hydratés via `loadRegistryJson` dans `tools/registry/dsl.mjs` avec 5 chargeurs `.mjs` de 0,1 Ko.
  - Mise à jour des 4 tests regex de contrat et déclaration explicite des 5 JSON dans `native/track-content-desktop/src/agent_registry/tool_governance.rs`.
- **Moteur Rust natif (`native_script_engine/`) sans démon Node au démarrage :**
  - Nouveaux modules sous `native/track-content-desktop/src/native_script_engine/` : `catalog.rs` (22,1 Ko, avec `WorkflowStep` untagged `Executable | Informational | Text`), `scheduler.rs` (16,3 Ko, `acquire_lease` unifié), `runner.rs` (26,2 Ko), `mod.rs` (19,1 Ko).
  - Raccordement dans `crates/tc-agent-cli/src/lib.rs` et `src/script_bridge.rs` : les 10 commandes cœur tournent en Rust natif ; le pont Node (`script-bridge.mjs`) n'est lancé paresseusement que pour les commandes héritées CapCut/Vectorize.
- **Macro native `editing-studio pipeline radio-cut` :**
  - Nouveau module `native/track-content-desktop/src/agent_cli/editing_studio/radio_cut.rs` (17,7 Ko) : import de la voix off validée, parsing SRT (BOM/CRLF/multiligne) ou répartition proportionnelle du texte script, création/mise à jour de chronologie, initialisation des passages `script-visuals` alignés et signalement des beats dépassant `max_beat_sec`.
  - Réexports `ScriptVisualSource` et `refresh_voice_reference_in_document` ajoutés dans `src/editing_studio/mod.rs`.
  - Raccordement dans `editing_studio.rs`, `pipeline.rs` (38,6 Ko), `agent_cli/mod.rs`, `catalog_cli_studio_ext.rs` (`cli.editing_studio.pipeline.radio_cut`) et `memory/agents/13-pipeline-script-vers-video.md`.
- **Validation Phase 2 (100 % CPU, après dernières éditions) :**
  - **Node (15 fichiers) :** **89/89 PASS**, 0 échec (15,96 s).
  - **Cargo Clippy (`--workspace --bins --tests -- -D warnings`) :** PASS (0 avertissement, 0 erreur).
  - **Tests Rust :**
    - `tc-agent-cli --lib native_script_engine` : **3/3 PASS** (0,90 s).
    - `tc-agent-cli --lib agent_registry` : **37/37 PASS** (1,90 s).
    - `tc-agent-cli --lib pipeline` : **2/2 PASS** (0,01 s).
    - `tc-agent-cli --lib radio_cut` : **3/3 PASS** (0,00 s).
    - `tc-agent-cli --lib catalog_lists_every_timeline_and_sequence_action` : **1/1 PASS** (0,06 s).
    - `tc-studio --lib index_md` : **2/2 PASS** (0,00 s).
  - **Smoke-tests CLI réels (`track-content-desktop.exe --compact`) :**
    - `scripts list` : catalogue actif retourné en JSON via `NativeScriptEngine` (zéro démon Node).
    - `editing-studio pipeline capabilities` : 6 commandes listées dont `radio-cut`.
    - `agent resolve --task "importer la voix off et le srt pour preparer le radio cut"` : `cli.editing_studio.pipeline.radio_cut` classé **#1**.
  - **Modularité :** tous les nouveaux fichiers Rust sont < 40 Ko (`scheduler.rs` 16,3 Ko, `radio_cut.rs` 17,7 Ko, `mod.rs` 19,1 Ko, `catalog.rs` 22,1 Ko, `runner.rs` 26,2 Ko, `pipeline.rs` 38,6 Ko).

## Phase 3 — Verrouillage intelligent, CLI `scripts` natif et macros `auto-beats` / `sound-design`

- **Durcissement ciblé du hook `PreToolUse` (`.agents/hooks/enforce-montage-workflows.mjs`) :**
  - Autorisation explicite des suites de tests (`node --test`, `pnpm test`, `cargo test`, `pytest`) et de la recherche lecture seule.
  - Blocage de l'appel direct aux 7 `EncapsulatedWorker` déclarés dans `GOVERNED_TOOLS` (`subject-mask-onnx.py`, `visual-human-detection.py`, `edge-tts-word-sync.py`, `gemini-tts-runner.mjs`, `gemini-tts-demo.mjs`, `studio-render.mjs`, `scene_media_processor.py`) avec renvoi vers la commande parente exacte.
  - Blocage de l'accès direct shell/script aux bases `TrackContent/Desktop/*.db|sqlite|sqlite3`.
  - Extension de `tests/enforce-montage-workflows-hook.test.mjs` couvrant les nouveaux refus et les commandes légitimes (`node -e`, `python -c`, `node --test`, `git grep`).
- **Extension native Rust de `scripts` (`native_script_engine/mod.rs`, `agent_scripts.rs`, `agent_cli/mod.rs`, `catalog_cli*.rs`) :**
  - Filtrage `active_only` dans `"catalog"` (`legacy: true` masqué quand activé, défaut `false` conservé pour compatibilité).
  - Nouvelles commandes CLI natives sans démon Node : `scripts list [--active-only | --exclude-legacy]`, `scripts search <query> [--active-only | --exclude-legacy]`, `scripts scheduler-status`.
  - Entrées ajoutées dans `agent_registry` (`cli.scripts.search`, `cli.scripts.scheduler_status`).
- **Macros natives `editing-studio pipeline auto-beats` et `sound-design` :**
  - `native/track-content-desktop/src/agent_cli/editing_studio/auto_beats.rs` (`25,0 Ko`) : découpe transactionnelle des passages longs (> `max_beat_sec`) sur la ponctuation et les pauses réelles détectées de la voix off (`detect_voice_pause_ends`), pré-affectation équilibrée des médiums (plafond Google Flow ≤ 25 %, anti-monotonie), contournement des passages déjà placés.
  - `native/track-content-desktop/src/agent_cli/editing_studio/sound_design.rs` (`20,3 Ko`) : transaction unique (1 Undo) appliquant ducking musique (`build_track_ducking_edits`), fondus d'entrée/sortie et accents SFX procéduraux CC0 espacés sur les entrées LiveScenes, graphiques, titres et coupes.
  - Raccordement dans `editing_studio.rs`, `pipeline.rs` (`39,6 Ko`, suggestions dans `status`), `agent_cli/mod.rs`, `catalog_cli_studio_ext.rs` (`cli.editing_studio.pipeline.auto_beats`, `cli.editing_studio.pipeline.sound_design`), `memory/agents/13-pipeline-script-vers-video.md` et règle permanente de frontière des 3 runtimes ajoutée dans `memory/agents/02-budget-automatisation.md`.
- **Validation Phase 3 (100 % CPU) :**
  - **Node (15 fichiers) :** **89/89 PASS**, 0 échec (`23,69 s`).
  - **Cargo Clippy (`--workspace --bins --tests -- -D warnings`) :** PASS (0 avertissement, 0 erreur).
  - **Tests Rust (`-p tc-agent-cli --lib`) :**
    - `native_script_engine` : **4/4 PASS** (`0,97 s`, dont `catalog_active_only_filters_legacy_scripts`).
    - `agent_registry` : **37/37 PASS** (`2,34 s`).
    - `pipeline` : **2/2 PASS** (`0,01 s`).
    - `radio_cut` : **3/3 PASS** (`0,00 s`).
    - `auto_beats` : **3/3 PASS** (`0,00 s`).
    - `sound_design` : **3/3 PASS** (`0,12 s`, après correction de `duration_us: 5_000_000` sur la fixture `a.png`).
    - `catalog_lists_every_timeline_and_sequence_action` : **1/1 PASS** (`0,08 s`).
  - **Modularité :** tous les modules Rust nouveaux/modifiés sont `< 40 Ko` (`scheduler.rs` 16,3 Ko, `radio_cut.rs` 17,7 Ko, `mod.rs` 20,2 Ko, `sound_design.rs` 20,3 Ko, `catalog.rs` 22,1 Ko, `auto_beats.rs` 25,0 Ko, `runner.rs` 26,2 Ko, `pipeline.rs` 39,6 Ko).
  - **Correctifs découverts par les smoke-tests live (et corrigés) :**
    - `native/track-content-desktop/src/agent_cli/agent_scripts.rs` : `scheduler_status()` envoie désormais `hub.cli.scripts.scheduler_status` pour respecter la garde cockpit `hub.` (vérifiée par `tests/native-script-bridge.test.mjs`).
    - `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` : ajout des alias `ducking musique`, `sfx automatiques` et `habillage sonore` sur `cli.editing_studio.pipeline.sound_design` afin de le classer #1 devant `timeline.edit`.
  - **Tests Rust (`agent_registry` re-exécuté après ces 2 correctifs) :** **37/37 PASS** (`1,51 s`).
  - **Smoke-tests CLI live (`track-content-desktop.exe --compact`, après fermeture du PID `3048` et rebuild dev en `40,46 s`) — 5/5 PASS :**
    - `scripts scheduler-status` : `{"active":[],"availableMemoryMiB":15051,"limits":{"cpuThreads":8,"minimumFreeMemoryMiB":4096,"totalMemoryMiB":32486}}` (natif Rust, zéro démon Node).
    - `scripts search visual --active-only` : `count: 5`, `active_only: true`.
    - `editing-studio pipeline capabilities` : 8 commandes + `workflow_order` en 8 étapes.
    - `agent resolve --task "decouper automatiquement les passages longs en beats visuels"` : `cli.editing_studio.pipeline.auto_beats` classé **#1**.
    - `agent resolve --task "ajouter ducking musique et sfx automatiques sur la timeline"` : `cli.editing_studio.pipeline.sound_design` classé **#1**.
