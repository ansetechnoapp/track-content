# LOT-X6-REPORT — Brique Unifiée `subject_mask` ONNX, Effets Sujet & `Behind People`, Détourage `Thumbnail Studio` & `Auto Reframe` 16:9 → 9:16

Date : 2026-12-17  
Spécification : [LOT-X6-SPEC.md](LOT-X6-SPEC.md)  
Statut : **VALIDÉ (7/7 portes passées à code retour 0 sur 8 cœurs logiques)**

---

## 1. Résumé d'implémentation (T22 à T24)

- **T22 (`subject_mask.rs` + `tools/subject-mask-onnx.py`) :**
  - Worker interne Python/ONNX (`tools/subject-mask-onnx.py`) exploitant `runtime/python/python.exe` + `onnxruntime` + `tools/models/yolov8n.onnx` (et `segmentation_onnx` optionnel via `SUBJECT_MASK_ONNX_PATH` / `models/u2netp.onnx`), sans aucune nouvelle dépendance.
  - Sonde honnête `probe_subject_mask_runtime()` (`ready: true, activeBackend: "yolo_bbox_embedded"`), cache contenu-adressé SHA-256 (`mask.png`, `cutout.png`, `meta.json`), extraction frame FFmpeg via `crate::worker::run_scheduled_media_command` avec garde RAII `Drop`, lancement Python via `crate::system_command::background_command`, et repli géométrique déterministe.
- **T23 (`subject_fx.rs`, `StudioCatalog` & `Thumbnail Studio`) :**
  - 3 effets sujet (`hand_drawn_outline`, `edge_sparkle`, `polaroid_popout`) + `behind_people` (`behind_characters: true` + `StageSemanticRole::Character` via `stage_director.rs`), exposés dans `StudioCatalog` (`subject:*`, domaine `effects`, catégorie `"Sujet & Corps"`).
  - `thumbnail_composer.rs` enrichi des champs rétrocompatibles `cutout_subject`, `cutout_outline_hex`, `subject_cutout_backend`, et bouton **`Détourer le sujet (ONNX)`** dans `FrameReviewThumbnailComposer.svelte`.
- **T24 (`auto_reframe.rs`) :**
  - `compute_smoothed_reframe_pan_keyframes` (lissage EMA `alpha = 0.35`, deadzone `0.04`, bornage `max_pan_px` sans bande noire).
  - `reframe_composition_to_9x16` : copie non destructive `16:9 → 9:16` (`1080×1920`), `MediaFitMode::Cover`, recalage `TextClip` dans la zone sûre `22..=76 %` (`font_size_px <= 58.0`).
- **Parité 100 % SSOT & UI v2 :**
  - 3 schémas JSON v1 (`studio-subject-mask-request.v1.schema.json`, `studio-subject-fx-request.v1.schema.json`, `studio-auto-reframe-request.v1.schema.json`).
  - Pont RPC `src/ui_bridge/studio_x6_ops.rs` + `studio_dispatch.rs` + `workspace_leases/guard.rs` (`READ_METHODS`).
  - CLI `src/agent_cli/editing_studio/subject_reframe.rs` + 4 actions enregistrées dans `src/agent_registry/catalog_cli_studio_ext.rs` avec mots-clés FR/EN et `typical_next`.
  - Store `studioX6.svelte.ts` + `StudioSubjectReframeBar.svelte` (100 % `tokens.css`) monté dans `StudioMontageView.svelte` (onglet `Effets`).

---

## 2. Contrôle des 11 fichiers protégés

`0` modification sur les 11 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).

---

## 3. Tailles exactes relevées via `Get-Item` (octets)

| Fichier | Taille (octets) | Plafond |
|---|---|---|
| `tools/subject-mask-onnx.py` | 5 648 | `< 14 000` |
| `src/editing_studio/subject_mask.rs` | 15 082 | `< 24 000` |
| `src/editing_studio/subject_fx.rs` | 12 348 | `< 18 000` |
| `src/editing_studio/auto_reframe.rs` | 8 811 | `< 20 000` |
| `src/ui_bridge/studio_x6_ops.rs` | 5 969 | `< 16 000` |
| `src/agent_cli/editing_studio/subject_reframe.rs` | 4 930 | `< 16 000` |
| `resources/ui-v2/src/lib/studio/studioX6.svelte.ts` | 2 320 | `< 9 000` |
| `resources/ui-v2/src/components/studio/StudioSubjectReframeBar.svelte` | 2 142 | `< 10 000` |
| `src/editing_studio/thumbnail_composer.rs` | 25 379 | `< 28 000` |
| `src/editing_studio/catalog.rs` | 24 634 | `< 26 500` |
| `src/editing_studio/catalog_sources.rs` | 21 571 | `< 22 000` |

---

## 4. Résultats des 7 Portes de Validation (8 cœurs logiques)

1. **Porte 1 — Intégrité fichiers protégés, tailles & hygiène :** `0` modification sur les 11 fichiers protégés, `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2 (`tokens.css` 100 %).
2. **Porte 2 — `pnpm --dir native/track-content-desktop/resources/ui-v2 check` :** `svelte-check found 0 errors and 0 warnings` (exit 0).
3. **Porte 3 — `pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** `✓ built in 27.75s`, `94` assets dans `dist/assets/` (exit 0).
4. **Porte 4 — `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` :** `0` warning, `0` erreur (exit 0).
5. **Porte 5 — 10 suites de tests ciblées (`-- --test-threads=1`) :**
   - `subject_mask` : **4 passed; 0 failed**
   - `subject_fx` : **4 passed; 0 failed**
   - `auto_reframe` : **4 passed; 0 failed**
   - `thumbnail_composer` : **4 passed; 0 failed**
   - `catalog` : **67 passed; 0 failed**
   - `workspace_leases` : **passed; 0 failed**
   - `agent_registry` : **25 passed; 0 failed**
   - `schemas` : **25 passed; 0 failed**
   - `parity_contract_tests` : **3 passed; 0 failed**
   - `no_unprotected_commands` : **7 passed; 0 failed**
6. **Porte 6 — `Invoke-MaintenanceGate.ps1 -SkipTests` :** `PASS` (`FAIL: 0`, `WARN: 0`, exit 0).
7. **Porte 7 — `cargo build --bin track-content-desktop` + smoke tests CLI :** `subject-mask probe` (`ready: true, activeBackend: "yolo_bbox_embedded"`), `agent search`, `catalog search --domain effects --query "Polaroid"` : exit 0.

---

## 5. Revalidation post-audit X6

Les 5 correctifs chirurgicaux de [LOT-X6-AUDIT.md](LOT-X6-AUDIT.md) ont été appliqués et revalidés séquentiellement sur les 8 cœurs logiques :

1. **Correctif 1 (`thumbnail_composer.rs` & `FrameReviewThumbnailComposer.svelte`) :** détourage ONNX réel (`extract_subject_mask` + `image::imageops::overlay` + `subject_cutout_backend`) dans `export_thumbnail_to_dir` + test unitaire `thumbnail_export_with_cutout_subject_sets_backend_and_writes_png` (`5/5`), et bouton **`Détourer le sujet (ONNX)`** câblé sur `studioX6.extractSubjectMask` + superposition canvas.
2. **Correctif 2 (`subject_mask.rs`, `subject_fx.rs`, `auto_reframe.rs`, `studio_x6_ops.rs`, `subject_reframe.rs`, `catalog.rs`) :** helper partagé `resolve_asset_disk_path`, helper partagé `sample_clip_subject_for_reframe` utilisé à la fois par RPC et CLI, et résolution `resolve_canonical_project_dir` pour le cache projet `media/subject_masks`.
3. **Correctif 3 (`subject_fx.rs` & `auto_reframe.rs`) :** keyframes jumelles `ScaleX` + `ScaleY` (`1.0 → 1.06`) sur `PolaroidPopout` (`4` keyframes vérifiées par test) et calcul de `frame` basé sur le `fps` réel de la composition.
4. **Correctif 4 (`subject_mask.rs`) :** `TempDirGuard` instancié immédiatement après `fs::create_dir_all(&tmp_dir)` avant l'appel FFmpeg.
5. **Correctif 5 (`agent_registry/tests.rs`, `studioX6.svelte.ts`, `StudioSubjectReframeBar.svelte`) :** test `search_discovers_x6_subject_mask_behind_people_and_auto_reframe` (`26/26`), transmission de `textClipId` pour `behind_people`, et confirmation `lastNotice` en `var(--success)` après `runAutoReframe(true)`.

### Tailles exactes relevées via `Get-Item`
- `tools/subject-mask-onnx.py` : `5 648` octets (`< 14 000`)
- `src/editing_studio/subject_mask.rs` : `15 396` octets (`< 24 000`)
- `src/editing_studio/subject_fx.rs` : `13 665` octets (`< 18 000`)
- `src/editing_studio/auto_reframe.rs` : `10 583` octets (`< 20 000`)
- `src/ui_bridge/studio_x6_ops.rs` : `5 429` octets (`< 16 000`)
- `src/agent_cli/editing_studio/subject_reframe.rs` : `5 294` octets (`< 16 000`)
- `resources/ui-v2/src/lib/studio/studioX6.svelte.ts` : `2 794` octets (`< 9 000`)
- `resources/ui-v2/src/components/studio/StudioSubjectReframeBar.svelte` : `2 300` octets (`< 10 000`)
- `src/editing_studio/thumbnail_composer.rs` : `26 918` octets (`< 28 000`)
- `src/editing_studio/catalog.rs` : `24 819` octets (`< 26 500`)
- `src/editing_studio/catalog_sources.rs` : `21 571` octets (`< 22 000`)

### Portes de revalidation (toutes à code retour 0)
- `pnpm check` : `0 errors and 0 warnings`
- `pnpm build` : `94` assets construits (`✓ built in 30.19s`)
- `cargo clippy --bins --tests -- -D warnings` : `0` warning, `0` erreur
- 10 suites ciblées (`-- --test-threads=1`) : `subject_mask` (5/5), `subject_fx` (4/4), `auto_reframe` (5/5), `thumbnail_composer` (5/5), `catalog` (67/67), `workspace_leases`, `agent_registry` (26/26), `schemas` (25/25), `parity_contract_tests` (3/3), `no_unprotected_commands` (7/7)
- `Invoke-MaintenanceGate.ps1 -SkipTests` : `PASS` (`FAIL: 0`, `WARN: 0`)
- `cargo build` debug + 4 smoke tests CLI (`subject-mask probe`, `agent search "detourage"`, `agent search "shorts 9:16"`, `catalog search --domain effects --query "Polaroid"`) : code retour 0.
