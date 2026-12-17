# LOT-X7-SPEC — Supervision Agent (Diff Timeline, IntelliSearch, BulkActionBar + Undo 8 s, Tableau de Bord Rétention) & Audit Global « Zéro Outil Isolé Invisible des Agents » (Clôture X1 → X7)

Date : 2026-12-17  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **Étape 0** (2 micro-durcissements X6) · **T25** (Diff Visuel Agent sur Timeline *Garder / Annuler ce bloc*) · **T26** (Recherche locale multi-projets *IntelliSearch*) · **T27** (`BulkActionBar` transversale + Undo 8 s) · **T28** (Tableau de bord rétention + benchmark petit agent) · **T29** (**Audit global de tout le projet « Zéro Outil Isolé Invisible des Agents »** + `tool_governance.rs` + test CI bloquant `zero_isolated_tools_contract`) + **Porte Qualité complète 6/6**.

---

## 0. Garde-fous Absolus & Inventaire Exact

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/src/editing_studio/text_audio.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
- `scripts/bridge-watch.ps1`

### Contraintes transversales obligatoires
- **Zéro nouvelle dépendance externe** (Rust pur + Svelte 5 + SQLite existants) et **zéro `std::process::Command::new`** brut (`no_unprotected_commands` 7/7 PASS).
- **100 % `tokens.css` (Clair & Sombre) :** **0** nouvelle couleur hexadécimale ni `rgba(...)` codée en dur dans UI v2 (`color-mix(in srgb, var(...) X%, transparent)` autorisé).
- **Scripts `.ps1` en ASCII pur :** si `packaging/Build-DesktopPackage.ps1` est mis à jour (ajout de `tools/subject-mask-onnx.py` dans `$criticalFiles`), vérifier `NonASCII = 0` et `ParseErrors = 0`.
- **Zéro warning & Zéro code mort :** `pnpm check` = `0 errors and 0 warnings`, `cargo clippy --bins --tests -- -D warnings` = `0 warning`, `0 #[allow(dead_code)]`.
- **Modularité stricte :**
  - `src/editing_studio/timeline_diff.rs` : **`< 18 000` octets**
  - `src/editing_studio/intelli_search.rs` : **`< 20 000` octets**
  - `src/editing_studio/retention_audit.rs` : **`< 18 000` octets**
  - `src/agent_registry/tool_governance.rs` : **`< 16 000` octets**
  - `src/ui_bridge/studio_x7_ops.rs` : **`< 16 000` octets**
  - `src/agent_cli/editing_studio/supervision.rs` : **`< 16 000` octets**
  - `resources/ui-v2/src/lib/studio/studioX7.svelte.ts` : **`< 9 000` octets**
  - `resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte` : **`< 9 000` octets**
  - `resources/ui-v2/src/components/studio/BulkActionBar.svelte` : **`< 8 000` octets**
  - `resources/ui-v2/src/components/studio/StudioRetentionDashboardCard.svelte` : **`< 9 000` octets**
  - `resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` : **`< 25 000` octets**
  - `resources/ui-v2/src/components/screens/ProjectsScreen.svelte` : **`< 15 000` octets**
  - `resources/ui-v2/src/components/studio/TabMedia.svelte` : **`< 31 000` octets**
  - `resources/ui-v2/src/components/studio/StudioMontageView.svelte` : **`< 21 500` octets**
  - `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`.

### Nouveaux fichiers à créer (14 fichiers)
1. `native/track-content-desktop/src/editing_studio/timeline_diff.rs` *(T25, `< 18 000 o`)*
2. `native/track-content-desktop/src/editing_studio/intelli_search.rs` *(T26, `< 20 000 o`)*
3. `native/track-content-desktop/src/editing_studio/retention_audit.rs` *(T28, `< 18 000 o`)*
4. `native/track-content-desktop/src/agent_registry/tool_governance.rs` *(T29 gouvernance « Zéro Outil Isolé », `< 16 000 o`)*
5. `native/track-content-desktop/src/ui_bridge/studio_x7_ops.rs` *(T25 + T26 + T28 RPC, `< 16 000 o`)*
6. `native/track-content-desktop/src/agent_cli/editing_studio/supervision.rs` *(T25 + T26 + T28 CLI, `< 16 000 o`)*
7. `native/track-content-desktop/schemas/studio-timeline-diff-request.v1.schema.json` *(T25)*
8. `native/track-content-desktop/schemas/studio-intellisearch-request.v1.schema.json` *(T26)*
9. `native/track-content-desktop/schemas/studio-retention-audit-request.v1.schema.json` *(T28)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioX7.svelte.ts` *(T25–T28 store, `< 9 000 o`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte` *(T25, `< 9 000 o`)*
12. `native/track-content-desktop/resources/ui-v2/src/components/studio/BulkActionBar.svelte` *(T27, `< 8 000 o`)*
13. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioRetentionDashboardCard.svelte` *(T28, `< 9 000 o`)*
14. `native/track-content-desktop/docs/agent-first/ZERO-ISOLATED-TOOLS-AUDIT.md` *(T29 rapport d'audit complet du projet)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X7-REPORT.md`

---

## 0.5 Étape 0 — 2 Micro-Durcissements X6 (5 min)

1. **`native/track-content-desktop/src/editing_studio/subject_fx.rs` (lignes ~78–97) :**
   - Dans `resolve_target_visual_clip`, remplacer les deux `.and_then(|a| a.source_path.clone())` des branches par défaut (`comp.video_clips.first()` et `comp.image_clips.first()`) par `.map(|a| resolve_asset_disk_path(a).to_string())`.
2. **`native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte` :**
   - Remplacer le dessin ponctuel sur `document.querySelector('canvas')` par un état réactif `let cutoutImage = $state<HTMLImageElement | null>(null);` + `let cutoutBackend = $state<string | null>(null);`.
   - Dans le `$effect` qui appelle `renderThumbnailToCanvas(ctx, loadedImage, snapshot, activeWorld, showYoutubeGuide)` ET dans `handleExport()`, si `cutoutImage` est chargé, dessiner `ctx.drawImage(cutoutImage, 0, 0, ctx.canvas.width, ctx.canvas.height)` après le rendu de fond (ainsi bouger un curseur de miniature ou exporter conserve intact le détourage ONNX), avec un bouton `Retirer détourage` lorsque actif.

---

## 1. Étape 1 (T25) — Diff Visuel Agent sur Timeline (`src/editing_studio/timeline_diff.rs` & `StudioAgentDiffBar.svelte`)

S'appuyer directement sur la table existante `lease_rollback_checkpoints` de `src/workspace_leases/snapshots.rs` (zéro nouvelle table dans `src/storage.rs` !).

### 1.1 Moteur Rust `src/editing_studio/timeline_diff.rs` (`< 18 000 o`, déclaré `pub mod timeline_diff;`)
- `pub struct TimelineDiffClipEntry` (`#[serde(rename_all = "camelCase")]`) : `{ clipId, kind: "video"|"image"|"text"|"audio"|"graphic", trackId, startUs, durationUs, label, changeKind: "added"|"removed"|"modified", detail }`.
- `pub struct CompositionDiffSummary` (`#[serde(rename_all = "camelCase")]`) : `{ addedClips, removedClips, modifiedClips, addedTransitions, modifiedGrades, totalChanges, summaryText }`.
- `pub fn compute_composition_diff(before: &Composition, after: &Composition) -> CompositionDiffSummary` :
  - Compare `video_clips`, `image_clips`, `text_clips`, `audio_clips`, `graphic_clips` par `clip_id` (ajouté si absent de `before`, supprimé si absent de `after`, modifié si `start_us`, `duration_us`, `text`, `clip_effects`, `clip_color_grades` ou `clip_stage_meta` diffère).
  - Compte aussi les écarts sur `clip_transitions` et `clip_color_grades`.
- Dans `src/workspace_leases/snapshots.rs` : ajouter deux petits helpers publics en lecture/marquage (sans casser les fonctions existantes) :
  - `pub fn load_checkpoint_before_composition(db_path: Option<&Path>, checkpoint_id: &str) -> LeaseResult<(LeaseRollbackCheckpointSummary, Composition)>`
  - `pub fn mark_checkpoint_accepted(db_path: Option<&Path>, checkpoint_id: &str) -> LeaseResult<bool>` (passe `rolled_back = 1` ou marque comme clos pour ne plus réafficher la bannière).
- Dans `src/editing_studio/timeline_diff.rs` :
  - `pub fn revert_single_clip_from_snapshot(current: &mut Composition, before: &Composition, clip_id: &str) -> Result<bool, String>` :
    - Si `clip_id` existe dans `before` et dans `current` → restaure le clip (plus ses `clip_effects`, `clip_color_grades`, `clip_stage_meta`) depuis `before`.
    - Si `clip_id` n'existait pas dans `before` (ajouté par l'agent) → supprime `clip_id` de `current` (et ses effets/grades/meta).
    - Si `clip_id` existait dans `before` mais a été supprimé dans `current` → le réinsère depuis `before`.
  - `pub fn inspect_agent_checkpoint_diff(...)` et `pub fn resolve_agent_checkpoint_diff(..., action: "keep" | "revert", clip_id: Option<&str>)`.

### 1.2 UI v2 `StudioAgentDiffBar.svelte` (`< 9 000 o`, `100 % tokens.css`)
- Monté en bandeau discret en haut de `StudioMontageView.svelte` uniquement si un checkpoint agent actif non résolu existe avec `totalChanges > 0`.
- Affiche : nom de l'agent (`ownerLabel`), résumé (`+N · ~M · -K`), boutons **`Tout garder`** (`keep`), **`Tout annuler`** (`revert`), et un bouton dépliant **`Détails`** listant chaque `TimelineDiffClipEntry` avec saut au timecode (`studio.seek(entry.startUs)`) et bouton **`Annuler ce clip`**.

---

## 2. Étape 2 (T26) — Recherche Locale Multi-Projets `IntelliSearch` (`src/editing_studio/intelli_search.rs` & `CommandPaletteModal.svelte`)

### 2.1 Moteur Rust `src/editing_studio/intelli_search.rs` (`< 20 000 o`, déclaré `pub mod intelli_search;`)
- `pub struct IntelliSearchHit` (`#[serde(rename_all = "camelCase")]`) : `{ id, sourceKind: "project"|"caption"|"media"|"catalog"|"creator_pattern"|"channel_plan", title, snippet, score: u32, projectId: Option<String>, compositionId: Option<String>, timeUs: Option<i64>, screen: String, studioView: Option<String> }`.
- `pub fn normalize_search_text(input: &str) -> String` : suppression des accents FR courants (`éèêë→e`, `àâä→a`, `îï→i`, `ôö→o`, `ùûü→u`, `ç→c`), minuscules, espaces normalisés.
- `pub fn expand_query_synonyms(tokens: &[String]) -> Vec<String>` : table déterministe FR/EN (`voix`/`voiceover`/`tts`, `legende`/`caption`/`sous-titre`, `bruitage`/`sfx`/`son`, `transition`/`cut`, `lut`/`filtre`/`grade`, `miniature`/`thumbnail`, `short`/`vertical`/`9:16`, `sujet`/`onnx`/`detourage`).
- `pub fn run_intellisearch(query: &str, limit: usize) -> Result<IntelliSearchResponse, String>` :
  - Interroge en lecture seule :
    1. Les projets SQLite (`Database::open()?.list_projects()`),
    2. Les compositions actives des 15 projets les plus récents (`StudioStore::list_compositions` : `text_clips` légendes/titres, `assets` médias, `sequences`),
    3. Le catalogue créatif unifié (`catalog::search_studio_catalog`),
    4. Les éléments du Plan Chaîne et les patterns du Hub Créateurs (en tolérant silencieusement une base vide en tests).
  - Trie par `score DESC`, tronque à `limit.clamp(1, 30)`, retourne `{ ok: true, query, totalHits, hits }`.
- Fonction pure testable hors-ligne `pub fn search_in_memory_corpus(query: &str, docs: &[IntelliSearchDoc], limit: usize) -> Vec<IntelliSearchHit>`.

### 2.2 Intégration `CommandPaletteModal.svelte` (`< 25 000 o`)
- Lorsque `query.trim().length >= 2`, appeler en debounce (180 ms) `rpc('studio.intellisearch.query', { query, limit: 8 })` en parallèle de `agent.registry.search`, et afficher les résultats dans la catégorie **`IntelliSearch · Projets & Médias`** avec saut 1-clic (`app.selectProject(hit.projectId)` + `app.openStudioView(hit.studioView)` + `studio.seek(hit.timeUs)` si présent).

---

## 3. Étape 3 (T27) — `BulkActionBar` Transversale + Undo 8 s (`BulkActionBar.svelte`, `ProjectsScreen.svelte`, `TabMedia.svelte`)

1. **Composant réutilisable `resources/ui-v2/src/components/studio/BulkActionBar.svelte` (`< 8 000 o`, `100 % tokens.css`) :**
   - Props : `selectedCount: number`, `totalCount: number`, `actions: Array<{ id: string; label: string; tone?: 'default' | 'accent' | 'danger'; onRun: () => Promise<void> | void }>`, `undoMessage: string | null`, `undoSecondsLeft: number`, `onUndo?: () => Promise<void> | void`, `onSelectAll: () => void`, `onClearSelection: () => void`.
   - Rendu flottant en bas du panneau hôte, accessible (`role="toolbar"`), avec barre d'Undo 8 s animée et bouton **`Annuler ({undoSecondsLeft} s)`**.
2. **Intégration `ProjectsScreen.svelte` (`< 15 000 o`) :**
   - Case à cocher discrète sur chaque carte projet + état `selectedProjectIds` + timer Undo 8 s.
   - Actions en lot : **`Archiver`** (ou **`Désarchiver`** si `showArchived`) qui appelle `rpc('projects.archive' / 'projects.unarchive', ...)` sur le lot, stocke les IDs pour 8 s et permet **`Annuler (8 s)`** réel pour inverser l'opération.
3. **Intégration `TabMedia.svelte` (`< 31 000 o`) :**
   - Mode sélection multiple par case à cocher sur les cartes médias du chutier + `<BulkActionBar>` permettant **`Insérer en lot sur timeline`** (séquentiel à partir du `playheadUs`) avec **`Annuler (8 s)`** (supprime les clips fraîchement insérés via `studio.deleteClips` / undo).

---

## 4. Étape 4 (T28) — Tableau de Bord Rétention & Benchmark Petit Agent (`src/editing_studio/retention_audit.rs` & `StudioRetentionDashboardCard.svelte`)

1. **Moteur Rust `src/editing_studio/retention_audit.rs` (`< 18 000 o`, déclaré `pub mod retention_audit;`) :**
   - `pub struct RetentionHotspot` (`#[serde(rename_all = "camelCase")]`) : `{ code, severity: "info"|"warning"|"blocker", startUs, durationUs, message, suggestedCommand }`.
   - `pub struct RetentionDashboardReport` (`#[serde(rename_all = "camelCase")]`) : `{ ok, retentionScore: u8, verdict: String, hookScore: u8, pacingScore: u8, audioScore: u8, captionsScore: u8, monetizationScore: i32, avgCutIntervalSec: f64, totalDurationSec: f64, hotspots: Vec<RetentionHotspot> }`.
   - `pub fn audit_composition_retention(comp: &Composition) -> RetentionDashboardReport` :
     - **Hook (0–15 s) :** vérifie présence d'un clip visuel + audio + au moins 2 événements (cut/titre/transition/keyframe) dans les 15 premières secondes.
     - **Pacing :** détecte tout plan visuel continu `> 8 s` sans keyframe ni effet (`STATIC_HOLD_TOO_LONG`, `suggestedCommand: "editing-studio transitions set --kind cross_dissolve"` ou `"editing-studio subject-fx apply --kind polaroid_popout"`).
     - **Audio & SFX :** vérifie présence voix off et au moins 1 SFX ou musique sur compositions `> 20 s` (`MISSING_AUDIO_DYNAMICS`, `suggestedCommand: "editing-studio catalog apply --id sfx:whoosh_soft"`).
     - **Légendes :** vérifie couverture sous-titres (`MISSING_CAPTIONS`, `suggestedCommand: "editing-studio captions generate --language fr --style doc_clean"`).
     - **Monétisation :** appelle `super::copyright_audit::audit_composition_copyright(comp)` pour inclure le score réel et tout bloqueur droits d'auteur.
   - **Test benchmark petit agent hors-ligne (`small_agent_end_to_end_studio_loop_benchmark`) :**
     - Simule un petit agent découvrant ses outils via `agent_registry::search`, appliquant SFX X4 + transition X5 + LUT X5 + effet sujet X6 sur une composition, comparant l'avant/après via `timeline_diff::compute_composition_diff`, annulant 1 clip précis via `revert_single_clip_from_snapshot`, puis validant l'amélioration du `retentionScore` via `audit_composition_retention`.
2. **UI v2 `StudioRetentionDashboardCard.svelte` (`< 9 000 o`, `100 % tokens.css`) :**
   - Monté dans `resources/ui-v2/src/components/studio/inspector/InspectorProjectDetails.svelte` (`6 268 o` → `< 8 000 o`) :
     - Bouton **`Auditer la rétention`**, affichage du score global `/100` + 5 barres compactes (`Hook`, `Rythme`, `Audio`, `Légendes`, `Droits`), et liste cliquable des `hotspots` (saut au `startUs` via `studio.seek(h.startUs)`).

---

## 5. Étape 5 (T29) — Audit Exhaustif de Tout le Projet « Zéro Outil Isolé Invisible des Agents » + Contrat CI Bloquant (`tool_governance.rs` + `ZERO-ISOLATED-TOOLS-AUDIT.md`)

**C'est un pilier stratégique de Track Content Desktop :** aucun outil, script ou runtime du dépôt ne doit être invisible des agents.

### 5.1 Inventaire Réel & Résorption des Outils Isolés (`ZERO-ISOLATED-TOOLS-AUDIT.md`)
1. Scanner **100 % des fichiers réels** de :
   - `tools/` (tous les `.py`, `.mjs`, `.js`, `.json` de modèles/catalogues, `tools/models/*`, `tools/whisper/*`),
   - `native/track-content-desktop/agent-control/*.mjs`,
   - `native/track-content-desktop/src/tool_catalog.rs::MODULES`,
   - `native/track-content-desktop/resources/editing-studio/` (Skills globaux audio/video/visual/motion),
   - `native/track-content-desktop/src/editing_studio/` (tous les moteurs X1 → X7 et historiques).
2. Pour **chaque** fichier exécutable sous `tools/` et `agent-control/`, déterminer son statut exact :
   - **`EXPOSED_SSOT`** (commande directe dans `agent_registry`),
   - **`ENCAPSULATED_INTERNAL_WORKER`** (appelé par Rust/CLI/Script allowlisté déjà indexé dans `agent_registry`, en nommant explicitement son `parent_command_id`),
   - **`PACKAGING_OR_TEST_ONLY`** (uniquement tests, packaging ou helpers internes non métier),
   - **`ORPHAN_REMEDIATED`** (tout outil utile découvert comme non indexé ou mal trouvable via `agent search`, immédiatement ajouté ou enrichi en mots-clés dans `src/agent_registry/catalog_cli_*.rs` / `catalog_scripts.rs` !).
3. **Packaging propre :** dans `native/track-content-desktop/packaging/Build-DesktopPackage.ps1` (ASCII pur strict), ajouter `'tools/subject-mask-onnx.py'` à côté de `'tools/visual-human-detection.py'` dans `$criticalFiles` pour garantir sa présence dans le paquet installé.
4. Rédiger **`native/track-content-desktop/docs/agent-first/ZERO-ISOLATED-TOOLS-AUDIT.md`** avec le tableau complet, les compteurs exacts (`total_tools_audited`, `exposed_ssot`, `encapsulated_workers`, `packaging_or_test`, `orphans_remediated`, `orphans_remaining: 0`), et la cartographie des 12+ requêtes `agent search` métier vérifiées.

### 5.2 Module `src/agent_registry/tool_governance.rs` (`< 16 000 o`) & Test CI Bloquant `zero_isolated_tools_contract`
Créer `native/track-content-desktop/src/agent_registry/tool_governance.rs` (déclaré `pub mod tool_governance;` dans `src/agent_registry/mod.rs`) :
- Définir `pub enum ToolGovernanceClass { ExposedSsot, EncapsulatedWorker, PackagingOrTest }` et `pub struct GovernedToolEntry { pub rel_path: &'static str, pub class: ToolGovernanceClass, pub parent_command_id: Option<&'static str>, pub rationale: &'static str }`.
- Recenser **100 % des scripts exécutables existants sous `tools/` (`.py`, `.mjs`, `.js`)** dans `GOVERNED_TOOLS: &[GovernedToolEntry]`.
- Exposer `pub fn audit_governed_tools(repo_root: &Path) -> Result<ToolGovernanceAuditReport, String>` qui scanne réellement le dossier `tools/` sur disque et signale **tout fichier exécutable non déclaré** dans `unclassified_files`, ainsi que **tout `parent_command_id` introuvable** dans `agent_registry::find_by_id(...)`.
- Ajouter dans **`src/agent_registry/tests.rs`** le test CI bloquant **`zero_isolated_tools_contract`** qui vérifie :
  1. `audit_governed_tools(&repo_root)` retourne **`unclassified_files.is_empty()`** et **`broken_parent_links.is_empty()`** *(bloquant pour toute future PR qui ajouterait un outil isolé dans `tools/`)*.
  2. **100 % des scripts `available_script_ids` de `crate::tool_catalog::MODULES`** sont présents dans `agent_registry::registry()`.
  3. **12 requêtes `execute_search` métier réelles** (couvrant toute la chaîne de production vidéo) retournent bien un outil natif Track Content Desktop :
     - `"detourage"` → `subject_mask`
     - `"shorts 9:16"` → `auto_reframe`
     - `"behind people"` → `subject_fx`
     - `"sous-titres whisper"` → `captions`
     - `"bruitage sfx"` → `catalog` / `sfx`
     - `"transition cut"` → `transitions`
     - `"lut couleur"` → `grade`
     - `"droit auteur monetisation"` → `copyright`
     - `"diff timeline agent"` → `timeline_diff`
     - `"recherche multi-projets"` → `intellisearch`
     - `"score retention"` → `retention`
     - `"miniature youtube"` → `thumbnail`

---

## 6. Étape 6 — Parité 100 % Agent-First X7 (Schémas v1 + RPC + CLI + SSOT + Garde-Bail)

1. **3 Schémas JSON v1 stricts (`additionalProperties: false`, Draft 2020-12, enregistrés dans `src/agent_cli/schemas.rs`) :**
   - `schemas/studio-timeline-diff-request.v1.schema.json`
   - `schemas/studio-intellisearch-request.v1.schema.json`
   - `schemas/studio-retention-audit-request.v1.schema.json`
2. **Handlers RPC (`src/ui_bridge/studio_x7_ops.rs`, `< 16 000 o` + dispatch dans `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.timeline_diff.inspect`
   - `studio.timeline_diff.resolve` *(émet `PushEvent("studio.composition.updated", { projectId, composition })` + retourne `"composition": saved`)*
   - `studio.intellisearch.query`
   - `studio.retention.audit`
3. **Garde-bail (`src/workspace_leases/guard.rs`) :**
   - Ajouter `"studio.timeline_diff.inspect"`, `"studio.intellisearch.query"`, `"studio.retention.audit"` dans `READ_METHODS`.
4. **CLI (`src/agent_cli/editing_studio/supervision.rs`, `< 16 000 o` + routage `editing_studio.rs` & `agent_cli.rs`) :**
   - `editing-studio timeline-diff inspect [--checkpoint <id>] [--project <id>] [--composition <id>]`
   - `editing-studio timeline-diff resolve --checkpoint <id> --action <keep|revert> [--clip-id <id>] [--project <id>] [--composition <id>]`
   - `editing-studio intellisearch query --query <texte> [--limit <n>]`
   - `editing-studio retention audit [--project <id>] [--composition <id>]`
5. **Enregistrement SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer les 4 actions CLI (`cli.editing_studio.timeline_diff.inspect`, `cli.editing_studio.timeline_diff.resolve`, `cli.editing_studio.intellisearch.query`, `cli.editing_studio.retention.audit`) avec mots-clés FR/EN riches et `typical_next`.
6. **Parité (`src/ui_bridge/parity_contract_tests.rs`) :**
   - Ajouter les 13 nouveaux fichiers code/schéma de X7 dans `expected_paths`.

---

## 7. Portes de Validation Séquentielles Obligatoires & Clôture 6/6 (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X7-REPORT.md` :

1. **Intégrité des 11 fichiers protégés, tailles exactes via `Get-Item`, ASCII `.ps1` & hygiène CSS :**
   - `0` modification sur les 11 fichiers protégés.
   - Tous les plafonds de taille de la Section 0 respectés, `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2, `Build-DesktopPackage.ps1` `NonASCII = 0` & `ParseErrors = 0`.
2. **Svelte Check strict :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   *(BLOQUANT : `0 errors and 0 warnings`.)*
3. **Build UI v2 multi-chunks :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
4. **Cargo Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings
   ```
5. **Suites de tests ciblées hors-ligne (`-- --test-threads=1`, toutes `0 failed`) :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop timeline_diff -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop intelli_search -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop retention_audit -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop subject_fx -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_leases -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands -- --test-threads=1
   ```
   *(Inclut `zero_isolated_tools_contract` et `small_agent_end_to_end_studio_loop_benchmark`.)*
6. **Porte Qualité Unifiée COMPLÈTE 6/6 (SANS `-SkipTests` pour clôture finale X1 → X7) :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *(BLOQUANT : `6/6 PASS`, `FAIL: 0`, `WARN: 0`.)*
7. **Build `debug` + Smoke Tests CLI & Découvrabilité réels :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio retention audit
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio intellisearch query --query "ASML" --limit 5
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio timeline-diff inspect
   native/track-content-desktop/target/debug/track-content-desktop.exe agent search --query "score retention"
   ```
   Consigner les tailles exactes (`Get-Item`), les résultats complets des 7 portes, le bilan de l'audit `ZERO-ISOLATED-TOOLS-AUDIT.md` et le contrôle des 11 fichiers protégés dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X7-REPORT.md`.
