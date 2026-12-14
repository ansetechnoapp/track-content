# Plan Directeur — Refonte UX & Ergonomie Transversale des Vues du Studio (Lots UX1 → UX2)

Date : 2026-12-14  
Statut global : **CLÔTURÉ À 100 % — Lots UX1 & UX2 VALIDÉS (Audit Cloud OK · 7/7 portes UX2 PASS : `StudioPreviewStage.svelte` 44 176 o → 29 751 o [-14,4 Ko], `pnpm check` 0 erreur et 0 warning hors fichier protégé `StudioTimelineStrip.svelte`, `0` directive `svelte-ignore` multi-code sans virgule, `pnpm build` 97 assets, `cargo clippy -D warnings` 0 warning, `parity_contract_tests` 3/3, `workspace_leases` 24/24, `Invoke-MaintenanceGate.ps1` PASS · 160/160 captures live `Ecran.zip` vérifiées)**  
Socle consolidé : Voice Studio Pro (Lots V1 & V2 validés à 100 %), Co-Édition Multi-Agents & Verrouillage de Zones Isolé par Projet (Lots W1 & W2 validés à 100 %), Architecture Unifiée Plans & Skills (Lots R1–R4 validés), UX Transversale Studio & Hygiène Lecteur (Lots UX1 & UX2 validés à 100 %).

---

## 1. Bilan des 5 Frictions Transversales Résolues (UX1 + UX2)

1. **Priorité humaine active (`touchHumanActivity`) — Résolu UX1 :** câblée sur les drags timeline (Montage, Motion, Texte, Visuels), les éditions Inspecteur et la saisie Script.
2. **Cohérence clavier, modales et feedback destructeur — Résolu UX1 & UX2 :** raccourcis clavier complets et bandeau d'erreur non destructif dans Visuels ; fermeture `Escape`, occlusion CEF, boutons destructifs rouges (`var(--error)`), garde `!s.purging` dans Nettoyage ; backdrops popovers convertis en `<button>` sémantiques et dialogues ARIA avec `tabindex="-1"`.
3. **Unification des modales Skills & vrai catalogue Visuels — Résolu UX1 :** `StudioSkillModals.svelte` partagé par les 5 vues (`Montage`, `Motion`, `Audio`, `Texte`, `Visuels`) + `<TabSkills section="visual_research" />` actif dans Visuels.
4. **Splitters, thème Clair/Sombre & zéro cul-de-sac — Résolu UX1 :** splitters `PointerEvent` (`setPointerCapture` + `pointercancel`/`blur`) partout, filtrage réel `isAudioOnlyTrack`, voile `<ZoneLockShield scope="visuals" />` sur Galerie + Préparation, synchro temps réel + `flushScriptDraft()` synchrone dans Texte, puces/en-têtes 100 % français dans Nettoyage, `TabMedia` et garde multi-suppression 2 clics dans `StudioInspector`.
5. **Modularité Lecteur & Hygiène `svelte-check` — Résolu UX2 :** `StudioPreviewStage.svelte` ramené de **44 176 o à 29 751 o** (+16,3 Ko de marge sous le plafond de 45 Ko) via 3 sous-modules propres (`previewMediaSync.ts`, `PreviewCanvasLayers.svelte`, `PreviewExpandedBar.svelte`), 2 vrais bugs `state_referenced_locally` corrigés (`TextCreativeSystemSection`, `MotionTemplatesView`), et `svelte-check` assaini de **70 warnings à 0 warning** sur tout le code modifiable (seuls 2 warnings préexistants subsistent dans le fichier strictement protégé `StudioTimelineStrip.svelte`).

---

## 2. Découpage & Clôture des 2 Lots (2/2 Validés)

| Lot | Nom | Périmètre & Preuves de Validation | Statut |
| :--- | :--- | :--- | :--- |
| **Lot UX1** | **Ergonomie, Co-Édition Humaine Active & Zéro Cul-de-Sac (Montage, Visuels, Texte, Nettoyage)** | Priorité humaine `touchHumanActivity`, `StudioSkillModals.svelte` unifié sur 5 vues + `<TabSkills section="visual_research" />`, filtrage réel `isAudioOnlyTrack`, voile Galerie + Préparation Visuels, bandeau d'erreur non destructif + raccourcis clavier Visuels, synchro temps réel + `flushScriptDraft()` synchrone Texte, splitters `PointerEvent` partout, boutons destructifs rouges + puces/titres français + `Escape`/occlusion CEF sur `CodeArtefactsPurgeModal` + timeline redimensionnable Nettoyage, `TabMedia` & double confirmation multi-suppression `StudioInspector`. 5/5 correctifs post-audit vérifiés, 6/6 portes PASS. | **Validé & Clôturé (`LOT-UX1-REPORT.md` + `LOT-UX1-AUDIT.md`)** |
| **Lot UX2** | **Allègement Lecteur (`StudioPreviewStage`) & Assainissement `svelte-check`** | Extraction de `previewMediaSync.ts` (7 171 o), `PreviewCanvasLayers.svelte` (9 962 o) et `PreviewExpandedBar.svelte` (1 195 o) ramenant `StudioPreviewStage.svelte` de 44 176 o à **29 751 o** (−14,4 Ko, API et `z-index` inchangés, enregistrés dans `parity_contract_tests.rs`) ; correction `state_referenced_locally` (`TextCreativeSystemSection`, `MotionTemplatesView`), 7 backdrops `<button>` + `shell.css`, `role="dialog"` + `tabindex="-1"` (`JobsTrayPopover`, `VideoReviewModals`), `role="slider"` (`MotionCurvePanel`), retrait `role="region"` (`TextAudioTimeline`), migration 100 % virgules Svelte 5 (`0` `svelte-ignore` espace), 7/7 portes PASS et vérification visuelle sur 160 captures (`Ecran.zip`). | **Validé & Clôturé (`LOT-UX2-REPORT.md` — 2026-12-14)** |

---

## 3. Garde-fous Vérifiés en Clôture

- **8 fichiers strictement protégés intacts :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs` (203 436 o), `studio.svelte.ts`, `audio.svelte.ts`, `state.svelte.ts`, `StudioTimelineStrip.svelte` (42 298 o) et `scripts/bridge-watch.ps1`.
- **Budget & qualité :** `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, `0 #[allow(dead_code)]`, `0` warning Clippy (`-D warnings`), `0` erreur `svelte-check`, `Invoke-MaintenanceGate.ps1` à **PASS (`FAIL: 0, WARN: 0`)**.
