# LOT-VS1-REPORT — Synchronisation Visuelle Temps Réel, Remplacement/Sync d'Assets, Zéro Cache Obsolète & Mode « ◎ Suivre l'agent »

Date : 2026-12-15  
Spécification : `native/track-content-desktop/docs/visual-sync-evolution/LOT-VS1-SPEC.md`

---

## 1. Vérification des Fichiers Protégés (0 octet modifié)

`git status --short` sur les 9 fichiers protégés : **sortie vide (0 fichier modifié)** :
- `native/track-content-desktop/Cargo.toml` : intact
- `native/track-content-desktop/Cargo.lock` : intact
- `native/track-content-desktop/resources/ui-v2/package.json` : intact
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml` : intact
- `native/track-content-desktop/src/storage.rs` : intact
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` : intact
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` : intact
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` : intact
- `scripts/bridge-watch.ps1` : intact

---

## 2. Résumé de l'Implémentation

### Étape 1 — Lien Source Vivant & Synchronisation Atomique
- `src/editing_studio/composition.rs` : ajout du champ optionnel rétrocompatible `source_path: Option<String>` sur `CompositionAsset`, renseigné dans `import_composition_asset_with_id_from_store(...)`.
- `src/editing_studio/composition_asset_sync.rs` : implémentation de `replace_composition_asset_from_store` et `sync_composition_assets_from_store` (écriture atomique `.staging` + vérification SHA-256 + préservation `asset_id` et liens clips + résolution `canonical_project_root` pour `--match-by-name` avec garde `ambiguous_name`).
- `src/editing_studio/mod.rs` : déclaration et ré-export de `composition_asset_sync`.

### Étape 2 — Parité CLI, JSON-RPC, Schéma v1 & Registre SSOT
- `schemas/timeline-replace-asset-request.v1.schema.json` : créé et enregistré dans `src/agent_cli/schemas.rs` et `src/ui_bridge/parity_contract_tests.rs`.
- `src/agent_cli/editing_studio/timeline_assets.rs`, `src/agent_cli/editing_studio.rs`, `src/agent_cli.rs` : commandes `editing-studio timeline replace-asset <request.json>` et `editing-studio timeline sync-assets <project-id> <composition-id> [--expected-revision <n>] [--match-by-name] [--dry-run]`.
- `src/ui_bridge/studio_timeline_ops.rs` & `src/ui_bridge/handlers/studio_dispatch.rs` : méthodes RPC `studio.composition.replace_asset` et `studio.composition.sync_assets` avec émission `studio.composition.updated`.
- `src/agent_registry/catalog_cli_studio_ext.rs` : enregistrement SSOT de `cli.editing_studio.timeline.replace_asset` et `cli.editing_studio.timeline.sync_assets`.

### Étape 3 — Zéro Cache Obsolète sur `/api/media` & Versionnement `mediaUrl`
- `src/ui_bridge/mod.rs` : `ETag: W/"{total}-{mtime_ns}"`, `Cache-Control: no-cache`, et réponse `304 Not Modified` sur `If-None-Match` (hors `Range`).
- `resources/ui-v2/src/lib/ipc.ts` : `mediaUrl(localPath, cacheKey?)` ajoutant `&v=...`.
- Propagation `cacheKey` (`asset.sha256?.slice(0, 12) ?? comp?.revision`) dans `PreviewCanvasLayers.svelte`, `TabMedia.svelte`, `TimelineTracksArea.svelte` et `VisualsTimeline.svelte`.

### Étape 4 — Push Temps Réel Enrichi & Mode « ◎ Suivre l'agent »
- `src/ui_bridge/cli_notify.rs` & `src/ui_bridge/mod.rs` : `notify_composition_changed_with_focus(...)` transmettant `focusTimecodeUs`, `summary`, `agentLabel`.
- `resources/ui-v2/src/lib/studioLiveSync.svelte.ts` : store réactif Svelte 5 (`followAgent`, `pausedByUser`, `lastActivity`, auto-seek après `80 ms`, masquage doux après `8 000 ms`).
- `resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` : bouton `.stage-follow-btn` (`◎ Suivre l’agent`).
- `resources/ui-v2/src/components/studio/StudioMontageView.svelte` : bandeau discret `role="status"` avec variables `tokens.css`.

---

## 3. Résultats des 10 Portes Séquentielles (`--jobs 2`)

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **PASS** (`0 errors and 0 warnings`)
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **PASS** (`vite build`, 97 assets générés)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` : **PASS** (`0 warning`)
4. `cargo test ... composition_asset_sync -- --test-threads=1` : **PASS** (`3 passed; 0 failed`)
5. `cargo test ... ui_bridge -- --test-threads=1` : **PASS** (`104 passed; 0 failed`, incluant `api_media_returns_no_cache_etag_and_304_on_if_none_match`)
6. `cargo test ... agent_registry -- --test-threads=1` : **PASS** (`25 passed; 0 failed`)
7. `cargo test ... parity_contract_tests -- --test-threads=1` : **PASS** (`3 passed; 0 failed`)
8. `cargo test ... schemas -- --test-threads=1` : **PASS** (`25 passed; 0 failed`)
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` : **PASS** (`FAIL: 0, WARN: 0`)
10. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` : **PASS** (code 0)

---

## 4. Validation Réelle sur EP01 ASML (`00000017`)

- **Dry-run (`--match-by-name --dry-run`)** : `scanned_count: 91`, `up_to_date_count: 6`, `unlinked_count: 1`, `items: 84` (`would_update`), `revision: 124`, `warnings: []`.
- **Synchronisation réelle (`--match-by-name`)** :
  - `project_id`: `projet-495c77b5-9bb0-400f-a755-23a2c328536b`
  - `composition_id`: `1d522a55-9f88-4975-a2a2-df9bc4761917`
  - `revision`: `125` (1 seule transaction SQLite)
  - `scanned_count`: `91`
  - `updated_count`: `84`
  - `up_to_date_count`: `6`
  - `unlinked_count`: `1`
  - `first_focus_timecode_us`: `0`
  - `warnings`: `[]`
- **Vérification `editing-studio text-audio check`** : `structurally_valid: true`, `errors: 0`, `warnings: 1` (estimation statique de débordement texte préexistante).
