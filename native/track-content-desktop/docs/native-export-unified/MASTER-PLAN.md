# Plan Directeur — Moteur d'Export Vidéo Long Terme `NativeUnified` (Lots EXP-1 → EXP-4.1)

- **Date :** 2026-12-25
- **Socle livré :** `NativeUnified` Lots `EXP-1 → EXP-4` **VALIDÉS et COMMITÉS** (`351c0e5d`, Porte 6/6 PASS, SSIM min `0,99527` / moy `0,99607`, `-14,0 LUFS`, EP01 ASML 8m24s exporté en `298,2 s` via `h264_qsv`, réexport incrémental `30,3 s`)
- **Lot actif :** **`LOT-EXP-4.1`** — Stabilisation chirurgicale WYSIWYG, encodage & hygiène suite à l'audit approfondi ligne par ligne sur `main @ a8faf76a`
- **Protocole d'exécution imposé :** **PHASE A (100 % CODE-ONLY D'ABORD)** suivie d'une **PHASE B (PASSE UNIQUE DE VALIDATION FINALE à 100 % CPU)**.

---

## 1. Tableau d'Avancement du Programme `NativeUnified`

| Lot | Spécification | Périmètre exact | Statut |
| :---: | :--- | :--- | :---: |
| **EXP-1 → EXP-4** | `LOT-EXP-1..4-SPEC.md` | Moteur unique `NativeUnified` (3 classes `A/B/C`, `h264_qsv`, audio `-14 LUFS`, `scene-engine/` partagé, `WebGL2Compositor`, capture CEF BGRA `TCF1`, cache spans SHA-256, purge PixiJS/HyperFrames, Gate `SSIM >= 0.995`). | **VALIDÉ (`351c0e5d`, `ALL-LOTS-FINAL-REPORT.md`)** |
| **EXP-4.1** | `LOT-EXP-4.1-SPEC.md` | **Stabilisation WYSIWYG & Encodage (10 correctifs vérifiés) :** `LeanIn` persistant (#1), `TransformGroup.origin_start_us` (#2), `overlaySplitsMedia` sans fallback CSS (#3), vidéo portrait tournée `MediaFacts` + garde `base_filters` (#4), 3 correctifs `webgl2Compositor.ts` (#5), `any_solo` audio embarqué (#6), alignement QSV 16 / `nv12` / `high` dans `tc-browser-session.mjs` (#7), orientation EXIF JPEG en `ClassC` (#8), purge `.receipt.json` / `.partial.*` / `.lock` (#9), test E2E réel `PreviewCanvasLayers.svelte` + plancher CEF `< 320 px` + 2 micro-fixes `cloud_stt` (#10). | **PRÊT POUR IMPLÉMENTATION** |
| **EXP-5** *(ultérieur)* | *(à planifier si besoin)* | Optimisation long-format `ClassC` sélective (`stage_camera` immobile, réduction des JPEG temporaires `osr_composite.rs`). | **Reporté (hors scope EXP-4.1)** |

---

## 2. Invariants & Garde-Fous Permanents

- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `pnpm-lock.yaml`, `scripts/bridge-watch.ps1`, `src/storage/mod.rs`, `src/editing_studio/timeline_edit.rs`, `StudioFrameReviewView.svelte`, données `project/00000020/**` et `medias/00000020/01_sources/**`.
- **Isolation stricte avec le chantier parallèle `asset_vault` (`LOT-FREE2`) :** ne toucher ni indexer **aucun** fichier `asset_vault/`, `studio_vault.rs`, `vault.rs`, `StudioVaultPanel.svelte`, `studioVault.svelte.ts`, `studio-vault-request.v1.schema.json`, `StudioCatalogBrowser.svelte`, `catalog.rs`, `catalog_sources.rs` dans le commit `LOT-EXP-4.1`.
- **Plafonds de taille :** `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`, `native_export/mod.rs <= 24 576 o`, `composition.rs < 155 000 o`, `webgl2Compositor.ts < 22 000 o`, `PreviewCanvasLayers.svelte < 24 000 o`.
- **Hygiène :** `0 #[allow(dead_code)]`, `0 std::process::Command::new` brut, `0` octet non-ASCII dans les `.ps1`, `100 % tokens.css`, `100 % CPU` (zéro `--jobs 2` ni `-threads 1`).
