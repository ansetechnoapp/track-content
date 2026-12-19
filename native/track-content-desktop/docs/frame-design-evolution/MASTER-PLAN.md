# Plan Directeur — Frame & Design : Atelier Instant `t`, Architecture 0 € & Zéro IA Locale (API Gemini Free Tier Vision + Google Flow CEF + Pur Rust) & Parallaxe 2.5D Agent-First (Lots FS1 → FS4)

Date : 2026-12-19 (Révision v3 — **CLÔTURÉ · 4/4 LOTS VALIDÉS**)  
Statut global : **100 % VALIDÉ & CLÔTURÉ (Audit Cloud OK + Passe Post-Audit OK + `Invoke-MaintenanceGate.ps1` 6/6 PASS à `2026-12-19 05:09:24`, `FAIL: 0, WARN: 0`)**  
Socle consolidé : `HEAD 08d1e6ea` + Lots FS1 → FS4 (`0` IA locale, `0 €` verrouillé `BILLING_REQUIRED_BLOCKED`, `10/10` commandes CLI/RPC/SSOT, `35` Skills Globaux, `1 667` tests Rust × 2 + `7` `no_unprotected_commands` PASS, UI v2 `dist/` reconstruit `107` assets `2 375.1 KB`, `track-content-desktop.exe` recompilé `77 350.0 KB`).

---

## 1. Décisions d'Architecture Validées & Livrées

1. **Renommage sans perte (`Frame sélectionnée` → `Frame & Design`) :**
   - Identifiant interne `frame_review` préservé à 100 % (`catalog.ts`, routes live, RPC `studio.frame_review.*`, `studio.design.*`, CLI `editing-studio frame-review ...`).
   - Les 4 modes existants (`Images de la timeline`, `Planche de conception`, `Captures vidéo`, `Studio Miniature 1280×720`) sont intégralement conservés avec correction des 2 bugs latents (`studio_frame_review.rs` `cutout_subject` et `FrameReviewThumbnailComposer.svelte` `sourceLocalPath`) et ajout du bouton **`Retoucher dans l'Atelier`** + passerelle **`Instant t → Design`** dans `PreviewHeaderBar.svelte`.
2. **Zéro IA Locale & Politique 0 € :**
   - `tools/frame-decompose-onnx.py` absent (`Test-Path = False`), 0 dépendance ONNX/LaMa/Depth/Python dans `src/editing_studio/frame_studio/`.
   - 3 voies gratuites : **`native_rust`** (baguette chroma, masque boîte/polygone, gomme diffusion multi-passes pur Rust), **`gemini_vision_free`** (`generativelanguage.googleapis.com/v1beta`, `gemini-3.8-flash`, clé env + Keyring Windows `voice_studio::keyring_store`), et **`google_flow_cef`** (`flow-handoff-prompt.json` + navigateur CEF intégré + `import-layers`).
   - Verrou strict **`BILLING_REQUIRED_BLOCKED`** actif par défaut sur `gemini_image_paid`.
3. **Atelier Instant `t` & Parallaxe 2.5D Agent-First :**
   - Capture réelle à l'instant `t` dans `ops.rs::capture_real_frame_from_store` (extraction FFmpeg sur `VideoClip` actif non désactivé sur piste visible, sinon `preview_capture::capture_composition_preview_from_store`).
   - Rendu visuel réel `<img>` (`bridge.mediaUrl` + `&rev=`), filtres CSS `grade`, SVG formes/flèches, cartes `callout_component`, drag/resize 4 angles + guides centre, Baguette Chroma, Gomme pinceau-masque, modale Grille 3 vues et **Aperçu Parallaxe 3D à la souris** avec cadre overscan.
   - Matérialisation atomique réelle dans SQLite (`materialize.rs` : `StudioStore`, repli `"main"`/vide sur la 1re composition, pistes `FD · Décor/Plan moyen/Sujet/Titres`, `ImageClip`, `TextClip`, SVG `ellipse`/`arrow`/`rect` + 6 composants `ChannelDna`, `ClipStageMeta`, keyframes `ScaleX`/`ScaleY` overscan, `StageCameraKey`, `subprojects::create_subproject_in_conn` et `PushEvent` `studio.composition.updated`).

---

## 2. Statut Final des 4 Lots (4/4 VALIDÉS)

| Lot / Vague | Spécification | Périmètre livré & vérifié | Statut final |
| :--- | :--- | :--- | :---: |
| **Lot FS1** | `LOT-FS1-SPEC.md` | Socle pur Rust `src/editing_studio/frame_studio/` (0 IA locale), `capture_real_frame_from_store`, `materialize_document_into_store` SQLite + `subprojects`, `inspect --parallax-test-grid`, 9 commandes CLI/RPC/SSOT + 4 schémas Draft 2020-12 + fix `studio_frame_review.rs` | **VALIDÉ (2026-12-19)** |
| **Lot FS2** | `LOT-FS2-SPEC.md` | Renommage `Frame & Design` (`catalog.ts`), conservation 100 % des 4 modes + fix `FrameReviewThumbnailComposer.svelte` (`sourceLocalPath`) + 5ᵉ mode `Atelier Instant t` (`FrameDesignCanvasStage`, `LayersPanel`, `InspectorPanel`, `StudioWorkspace`, `frameDesignStore`, `frame-design.css` 100 % `tokens.css`) + bouton `Instant t → Design` (`PreviewHeaderBar.svelte`) | **VALIDÉ (2026-12-19)** |
| **Lot FS3** | `LOT-FS3-SPEC.md` | `cloud.rs` (`gemini_vision_free` env + Keyring Windows + verrou `BILLING_REQUIRED_BLOCKED` sur `gemini_image_paid`) + `components.rs` (6 composants éditoriaux SVG `ChannelDna`) + 10ᵉ commande `frame-studio components` | **VALIDÉ (2026-12-19)** |
| **Lot FS4** | `LOT-FS4-SPEC.md` | 35ᵉ Skill Global `frame_design_parallax_studio` (`video_montage = 10`, total `35`, synchro `SKILL.md`) + 2 verrous `active_planner/verifier/quality.rs` + `parity_contract_tests.rs` + `agent_registry/tests.rs` + `Invoke-MaintenanceGate.ps1` **6/6 PASS (`05:09:24`)** | **VALIDÉ (2026-12-19)** |

---

## 3. Garde-fous & Contrôles Finaux Vérifiés

- **10 fichiers protégés :** `0` octet modifié (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`).
- **Porte de Maintenance Unifiée (`docs/maintenance-gate-report.md` — `2026-12-19 05:09:24`) :** **6/6 PASS (`FAIL: 0, WARN: 0`)** — Hygiene PASS, Modularity PASS (`Rust >200KB: 0`, `UI v2 >45KB: 0`), Cargo Check PASS, Clippy `-D warnings` PASS (`0` warning), Cargo Test PASS (`1667 × 2 + 7`, `0 failed`), UI v2 `pnpm check & build` PASS (`0` error, `107` assets, `2 375.1 KB`).
- **Point de suivi non bloquant (dette mineure) :** `src/editing_studio/frame_studio/tests.rs` conserve ses 7 tests unitaires verts (les 4 tests d'intégration additionnels suggérés dans `LOT-FS1234-AUDIT.md` §5 pourront être ajoutés lors d'une prochaine passe sans bloquer la mise en service).
