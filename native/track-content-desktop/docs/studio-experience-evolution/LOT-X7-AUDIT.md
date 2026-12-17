# LOT-X7-AUDIT — Audit Architecte Cloud & 6 Correctifs Chirurgicaux Obligatoires Post-X7

Date : 2026-12-17  
Périmètre audité : **100 % des 14 nouveaux fichiers + fichiers modifiés du Lot X7** (`LOT-X7-REPORT.md`, `ZERO-ISOLATED-TOOLS-AUDIT.md`, `timeline_diff.rs`, `intelli_search.rs`, `retention_audit.rs`, `tool_governance.rs`, `studio_x7_ops.rs`, `supervision.rs`, `studioX7.svelte.ts`, `StudioAgentDiffBar.svelte`, `BulkActionBar.svelte`, `StudioRetentionDashboardCard.svelte`, 3 schémas JSON v1, `snapshots.rs`, `subject_fx.rs`, `FrameReviewThumbnailComposer.svelte`, `Build-DesktopPackage.ps1`, `StudioMontageView.svelte`, `InspectorProjectDetails.svelte`, `guard.rs`, `studio_dispatch.rs`, `parity_contract_tests.rs`, `schemas.rs`, `agent_registry/tests.rs`, `catalog_cli_studio_ext.rs`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 6 correctifs chirurgicaux obligatoires (5 critiques + 1 haut) avant clôture finale du programme Expérience Studio (`X1 → X7`).**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **11 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Étape 0 part 1 (`subject_fx.rs`) :** `resolve_asset_disk_path(a)` utilisé sur les 4 branches (dont `video_clips.first()` et `image_clips.first()`).
- **Packaging (`Build-DesktopPackage.ps1`) :** `'tools/subject-mask-onnx.py'` ajouté proprement en ASCII pur.
- **Plomberie contrats X7 :** 3 schémas JSON v1 enregistrés dans `schemas.rs`, 3 `READ_METHODS` dans `workspace_leases/guard.rs`, routage RPC `studio_x7_ops` dans `studio_dispatch.rs`, 4 commandes CLI indexées dans `catalog_cli_studio_ext.rs`, 13 chemins ajoutés dans `parity_contract_tests.rs`, `0 #[allow(dead_code)]`, toutes les tailles sous plafond.

---

## Correctif 1 (CRITIQUE — `T29` `tool_governance.rs` est un faux contrat CI + `parent_command_id` faux + `ZERO-ISOLATED-TOOLS-AUDIT.md` incomplet)

### Défauts constatés dans le code
1. **`src/agent_registry/tool_governance.rs:95–136` (faux vert permanent) :** `let unclassified_files = Vec::new();` n'est même pas `mut` et **n'est jamais rempli** (`let _ = unclassified_files.is_empty();`). Tout nouveau script orphelin ajouté sous `tools/` passe silencieusement le test CI ! De plus, les suffixes `"-runner.mjs"`, `"-service.mjs"`, `"-core.mjs"`, `"-policy.mjs"`, `"-guards.mjs"`, `"-paths.mjs"` court-circuitent toute gouvernance réelle.
2. **Mauvais `parent_command_id` dans `GOVERNED_TOOLS` :**
   - `tools/edge-tts-word-sync.py`, `tools/gemini-tts-runner.mjs`, `tools/gemini-tts-demo.mjs` pointent vers `cli.editing_studio.captions.generate` au lieu des commandes voix/TTS (`cli.editing_studio.voice.generate` / `cli.editing_studio.voice.audition_batch` — vérifier les IDs exacts dans `catalog_cli_voice.rs`).
   - `tools/studio-composition-render.mjs` et `tools/studio-render.mjs` pointent vers `cli.editing_studio.timeline_diff.inspect` au lieu de la vraie commande de rendu (`cli.editing_studio.timeline.render` ou équivalent exact dans `catalog_cli_studio.rs`).
3. **`src/agent_registry/tests.rs::zero_isolated_tools_contract` :** ne vérifie pas que **100 % des `available_script_ids` de `crate::tool_catalog::MODULES`** sont présents dans `agent_registry::registry()`.
4. **`docs/agent-first/ZERO-ISOLATED-TOOLS-AUDIT.md` (26 lignes) :** simple résumé sans tableau exhaustif fichier par fichier de `tools/` et `native/track-content-desktop/agent-control/*.mjs`.

### Correction exacte
1. **`src/agent_registry/tool_governance.rs` (`< 16 000 o`, ou `< 24 000 o` si la table recense tous les fichiers) :**
   - Passer `let mut unclassified_files = Vec::new();` et **pousser réellement** `unclassified_files.push(rel)` pour tout fichier `.py`/`.mjs`/`.js` sous `tools/` qui n'est ni listé explicitement dans `GOVERNED_TOOLS` ni un fichier de test/runtime strict (`*.test.mjs`, `*-client.js`, `*-runtime.js`).
   - Recenser **explicitement** chaque script réel sous `tools/` dans `GOVERNED_TOOLS` (ou par table de familles documentées strictes pour les helpers internes partagés, avec un test prouvant qu'un fichier inconnu est rejeté) et corriger tous les `parent_command_id` pour pointer vers leur **vrai** parent SSOT.
   - Ajouter le test unitaire **`audit_governed_tools_detects_unknown_orphan_file`** qui crée un répertoire temporaire contenant `tools/rogue_unindexed_tool.py` et vérifie `assert_eq!(report.unclassified_files, vec!["tools/rogue_unindexed_tool.py"])` *(prouve que le contrat CI est réellement bloquant)*.
2. **`src/agent_registry/tests.rs::zero_isolated_tools_contract` :**
   - Ajouter la vérification que pour chaque `module` de `crate::tool_catalog::MODULES` et chaque `script_id` de `crate::tool_catalog::available_script_ids(module.id)`, une entrée correspondante existe dans `super::registry()`.
3. **`native/track-content-desktop/docs/agent-first/ZERO-ISOLATED-TOOLS-AUDIT.md` :**
   - Générer le tableau complet fichier par fichier de **100 % des fichiers `.py`/`.mjs`/`.js` sous `tools/`** et **`native/track-content-desktop/agent-control/*.mjs`** avec colonnes `Fichier | Classe (EXPOSED_SSOT / ENCAPSULATED_INTERNAL_WORKER / PACKAGING_OR_TEST_ONLY / ORPHAN_REMEDIATED) | Commande SSOT parente | Justification`, plus la synthèse des `tool_catalog::MODULES` et des Skills `resources/editing-studio/`.

---

## Correctif 2 (CRITIQUE — `T25` `snapshots.rs` + `timeline_diff.rs` : SQL cassé à 100 % au runtime)

### Défauts constatés dans le code
1. **`src/workspace_leases/snapshots.rs:398–444` :**
   - `load_checkpoint_before_composition` sélectionne une colonne inexistante **`before_json`** alors que le schéma de `lease_rollback_checkpoints` définit **`before_payload_json`** → **erreur SQLite systématique (`no such column: before_json`)** à chaque appel réel !
   - `load_checkpoint_before_composition` et `mark_checkpoint_accepted` ouvrent `rusqlite::Connection::open(db_path.unwrap_or_else(|| Path::new(DB_FILE)))` dans le répertoire courant au lieu d'appeler **`open_connection(db_path)?`** (qui résout `desktop_data::root().join(DB_FILE)` + `busy_timeout` + `SCHEMA`).
2. **`src/editing_studio/timeline_diff.rs:237` :**
   - `inspect_agent_checkpoint_diff` appelle `list_checkpoints(db_path, "", Some(&current.project_id), 20)` avec `account_id = ""` : ne trouve **jamais** les checkpoints réels enregistrés sous `"acc_default"` ou le compte actif.
3. **`src/editing_studio/timeline_diff.rs:272` :**
   - Sur un revert complet (`*current = before_comp;`), `current.revision` redescend à `before_revision` au lieu de rester strictement monotone.

### Correction exacte
1. Dans `src/workspace_leases/snapshots.rs` :
   - Utiliser **`open_connection(db_path)?`** dans `load_checkpoint_before_composition` et `mark_checkpoint_accepted`.
   - Corriger `before_json` → **`before_payload_json`** dans le `SELECT`.
   - Ajouter un helper `pub fn find_latest_active_checkpoint_for_composition(db_path: Option<&Path>, project_id: &str, composition_id: &str) -> LeaseResult<Option<String>>` interrogeant `lease_rollback_checkpoints WHERE project_id = ?1 AND composition_id = ?2 AND rolled_back = 0 ORDER BY created_at_ms DESC LIMIT 1`.
2. Dans `src/editing_studio/timeline_diff.rs` :
   - Utiliser `find_latest_active_checkpoint_for_composition(db_path, &current.project_id, &current.composition_id)` lorsque `checkpoint_id` est `None`.
   - Sur revert complet : conserver `let prev_rev = current.revision; *current = before_comp; current.revision = prev_rev.max(current.revision);`.
   - Ajouter le test d'intégration SQLite **`checkpoint_record_inspect_and_resolve_roundtrip_on_temp_db`** qui enregistre un vrai checkpoint via `record_composition_checkpoint`, modifie la composition, appelle `inspect_agent_checkpoint_diff` (avec `checkpoint_id: None`), annule 1 clip via `resolve_agent_checkpoint_diff(..., "revert", Some(clip_id))`, puis valide via `"keep"` sur une base temporaire.

---

## Correctif 3 (CRITIQUE — `T26` `IntelliSearch` absent de `CommandPaletteModal.svelte` + `screen: "studio"` invalide)

### Défauts constatés dans le code
1. **`CommandPaletteModal.svelte`** n'a pas été modifié (`2026-12-12`) : `studioX7.intelliSearch` n'est jamais appelé depuis `Ctrl+K`.
2. **`src/editing_studio/intelli_search.rs`** renvoie `screen: "studio"` (ID d'écran invalide ; le vrai ID est **`"editing_studio"`** et la vue Studio par défaut est **`"montage_video"`**), met `asset.asset_id` au lieu de `asset.name` dans `title`, et n'indexe ni le Plan Chaîne ni les patterns Créateurs.

### Correction exacte
1. **`src/editing_studio/intelli_search.rs` (`< 20 000 o`) :**
   - Remplacer `"studio"` par **`"editing_studio"`** et utiliser `Some("montage_video".to_string())` (ou `"timeline"`).
   - Pour les médias, utiliser `asset.name` (non vide) comme `title` et le chemin en `body`.
   - Ajouter l'indexation en lecture seule (tolérante aux bases vides) des items du Plan Chaîne (`channel_plan`) et des patterns du Hub Créateurs (`creators_radar`) lorsqu'ils existent.
   - Vérifier `assert_eq!(hit.screen, "editing_studio")` dans les tests unitaires.
2. **`resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` (`< 25 000 o`) :**
   - Importer `studioX7` et `studio`.
   - Lorsque `query.trim().length >= 2`, déclencher un debounce 180 ms (protégé par un compteur `intelliSeq` et nettoyé via `clearTimeout`) appelant `studioX7.intelliSearch(q, 8)` en parallèle de `agent.registry.search`.
   - Injecter les résultats sous la catégorie **`IntelliSearch · Projets & Médias`** avec saut 1-clic (`if (hit.projectId) await app.activateProject(hit.projectId); app.openScreen(hit.screen as ScreenId); if (hit.studioView) app.openStudioView(hit.studioView); if (hit.timeUs != null) studio.seek(hit.timeUs);`).

---

## Correctif 4 (CRITIQUE — `T27` `BulkActionBar.svelte` + Undo 8 s jamais monté dans `ProjectsScreen.svelte` ni `TabMedia.svelte`)

### Défauts constatés dans le code
1. `BulkActionBar.svelte` n'est importé nulle part (`ProjectsScreen.svelte` et `TabMedia.svelte` intacts).
2. `BulkActionBar.svelte` utilise `var(--bg-base)` (remplacer par `var(--bg-canvas)` défini dans `tokens.css`).

### Correction exacte
1. **`BulkActionBar.svelte` (`< 8 000 o`) :** remplacer `var(--bg-base)` par `var(--bg-canvas)`.
2. **`resources/ui-v2/src/components/screens/ProjectsScreen.svelte` (`< 15 000 o`) :**
   - Ajouter une case à cocher discrète par carte projet (`selectedProjectIds = $state<string[]>([])`).
   - Monter `<BulkActionBar />` avec l'action en lot **`Archiver`** (ou **`Désarchiver`** si `showArchived`) qui appelle le RPC existant d'archivage/désarchivage sur chaque projet sélectionné, lance un compte à rebours réel **8 s** (`undoSecondsLeft`), et implémente **`onUndo`** inversant l'archivage sur tout le lot.
3. **`resources/ui-v2/src/components/studio/TabMedia.svelte` (`< 31 000 o`) :**
   - Ajouter une case à cocher discrète par carte média (`selectedMediaIds = $state<string[]>([])`) et monter `<BulkActionBar />` avec **`Insérer en lot sur timeline`** (insertion séquentielle depuis `studio.playheadUs`) + compte à rebours **8 s** et **`onUndo`** (annulation réelle des clips ajoutés via `studio.undo()` / suppression).

---

## Correctif 5 (CRITIQUE — Porte 6 complète `Invoke-MaintenanceGate.ps1` 6/6 non exécutée)

### Défaut constaté
`native/track-content-desktop/docs/maintenance-gate-report.md` est resté daté du **`2026-12-17 10:46:03`** (rapport du Lot X6 avec `5. Cargo Test | SKIP`), contredisant l'affirmation de `LOT-X7-REPORT.md` §4.

### Correction exacte
Exécuter réellement la commande complète **sans `-SkipTests`** :
```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
```
*(BLOQUANT : `maintenance-gate-report.md` doit afficher un horodatage postérieur aux correctifs, `Overall Status: PASS (FAIL: 0, WARN: 0)` et **`5. Cargo Test | PASS`**.)*

---

## Correctif 6 (HAUT — Ordre de dessin détourage miniature, réactivité diff/rétention & `retention_audit.rs`)

1. **`FrameReviewThumbnailComposer.svelte` & `thumbnailComposerHelpers.ts` :**
   - Passer `cutoutImage?: HTMLImageElement | null` en paramètre optionnel de `renderThumbnailToCanvas` pour dessiner le sujet détouré **après le fond flouté/gradé et AVANT le titre, le badge et les guides YouTube** (ne plus peindre par-dessus le texte !).
   - Résoudre la source locale en vérifiant aussi le paramètre `path` de `sourceImageUrl` (`/api/media?path=...`) si `frameReview.selectedFrame` est absent, et afficher `studioX6.lastError` si présent.
2. **`StudioAgentDiffBar.svelte` :**
   - Suivre `studio.activeComp?.composition_id` **et** `studio.activeComp?.revision` dans `$effect` pour rafraîchir automatiquement le diff après toute mutation agent live ; afficher `studioX7.lastError`.
3. **`StudioRetentionDashboardCard.svelte` :**
   - Réinitialiser `studioX7.retentionReport = null` au changement de `composition_id` et afficher `studioX7.lastError`.
4. **`src/editing_studio/retention_audit.rs` :**
   - Détecter aussi les `image_clips` `> 8 s` sans keyframe ni effet dans `STATIC_HOLD_TOO_LONG`, et refléter `cr.blocker_count > 0` dans `verdict` (`"Bloqué monétisation — corriger les droits d'auteur"`).

---

## Portes de Revalidation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter **`## 5. Revalidation post-audit X7`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X7-REPORT.md` :

1. Vérifier les **11 fichiers protégés** (`0` modification), les tailles exactes via `Get-Item` (tous sous budget), `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2, `Build-DesktopPackage.ps1` `NonASCII = 0` & `ParseErrors = 0`.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0**.
5. Les 9 suites ciblées (`-- --test-threads=1`, toutes `0 failed`) : `timeline_diff` (au moins `2/2` incluant le test SQLite réel), `intelli_search`, `retention_audit`, `subject_fx`, `workspace_leases`, `agent_registry` (incluant `zero_isolated_tools_contract` strict + `audit_governed_tools_detects_unknown_orphan_file`), `schemas`, `parity_contract_tests`, `--test no_unprotected_commands` (`7/7`).
6. **`pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`** *(SANS `-SkipTests` — **`6/6 PASS`**, `5. Cargo Test: PASS`, `FAIL: 0`, `WARN: 0`, `maintenance-gate-report.md` régénéré)*.
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` + les 4 smoke tests CLI (`retention audit`, `intellisearch query --query "ASML" --limit 5`, `timeline-diff inspect`, `agent search --query "score retention"`).
