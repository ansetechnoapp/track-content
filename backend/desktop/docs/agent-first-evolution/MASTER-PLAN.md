# Plan Directeur — Track Content Desktop : Éradication `egui`, Architecture Agent-First & Refonte UX UI v2

Date de clôture : 2026-12-09  
Statut global : **CLÔTURÉ — 6/6 LOTS VALIDÉS + HOTFIX LIVE H1 AUDITÉ & LIVRÉ (`tc_v1.55.1`)**  
Autorité produit : UI v2 (WebView2 / Svelte 5 + Hôte fenêtre natif `tao` + Cœur Rust CLI/JSON-RPC/WS + CEF isolé pour Navigateur et HyperFrames)  
Décision actée : **UI v2 est l'unique interface officielle de Track Content Desktop. La règle historique de parité stricte 1:1 avec `egui` est définitivement levée, et 100 % du code `egui` / `eframe` a été supprimé sans code mort.**

---

## 1. Bilan Final des Lots & Hotfix Live

| Lot | Nom | Livrables & Preuves de validation | Statut |
| :--- | :--- | :--- | :--- |
| **Lot E1** | Purge des écrans `egui` & levée 1:1 | Bascule UI v2 unique GUI, extraction helpers non-UI vers `src/services/`, suppression de 168 fichiers / 7,0 Mo d'`egui`, 0 warning Clippy, 1 283 tests PASS (`LOT-E1-REPORT.md`). | **Validé (Audit cloud OK)** |
| **Lot E2** | Éradication totale `eframe` / `egui_extras` | Introduction `src/host_window.rs`, migration `src/ui_v2/mod.rs` vers `tao = "=0.34.8"`, retrait `eframe` + `egui_extras` + `unicode-segmentation` + `gui-diagnostics` (**-91 crates**, 0 crate `egui`/`eframe`, 1 272 tests PASS, `LOT-E2-REPORT.md`). | **Validé (Audit cloud OK)** |
| **Lot A1** | Cœur Agent-First & Audio natif dans UI v2 | `agent_runtime::RuntimeActor` dans `UiV2HostApp`, `desktop inspect` (CLI + RPC), notification CLI → `UiBridgeServer` → WebSocket, `NativePlaybackEngine` hébergé dans UI v2, retrait des 3 annotations `// LOT-A1` (`LOT-A1-REPORT.md`). | **Validé (Audit cloud OK)** |
| **Lot S1** | Assainissement du Shell & Rationalisation | Clôture Clippy `--all-targets` à 0 warning, `WorkPanelMediaViewer` + `rfd` sécurisé + test sandbox `/api/media`, archivage projet (`projects.set_archived` + priorité `Info.md`), `homeStore.focusZone`, purge `WorkspaceScreens.svelte`, `Tabstrip` visible sur `browser`, `CONTEXTE ACTIF` manuel, sync `ActivityBar`/`Sidebar`, hub 3 onglets `Projets & Médias` (1 282 tests PASS, `LOT-S1-REPORT.md`). | **Validé (Audit cloud OK)** |
| **Lot S2** | SSOT Timelines, Modularité Shell & Parcours Studio | Modularisation `state.svelte.ts` (**31 573 o ≤ 32 Ko**), `TimelineViewportStore` partagé sur les 4 timelines + *Optimistic Drag Lock* & annulation propre `pointercancel`/`blur` + drop OS audio, invalidation temps réel `composition.revision` sur Visuels/FrameReview/CodeArtefacts, passerelles `Production → Scripts agents → Studio`, 4 phases Studio dans `Sidebar.svelte`, et distinction *Bibliothèque Motion* vs *Motion & Vector* (1 282 tests PASS, `LOT-S2-REPORT.md`). | **Validé (Audit cloud OK)** |
| **Lot U1** | Finition transversale & Porte Qualité 6/6 | Palette `Ctrl+K` (`CommandPaletteModal.svelte`, thème réactif, occlusion CEF complète), panneau *Santé Agent-First* (`SettingsAgentHealthCard.svelte`), audit 100 % `tokens.css` clair/sombre, états vides actionnables (`StudioFrameReviewView` & `VideoReviewStage`), clôture `maintenance-roadmap.md`, et `Invoke-MaintenanceGate.ps1` à **6/6 PASS (`FAIL: 0, WARN: 0`)** (`LOT-U1-REPORT.md`). | **Validé (Audit cloud OK)** |
| **Hotfix H1** | Correctif test live vidéo (CEF HyperFrames, Lecteur/Audio, Navigateur) | Conteneur Win32 synchrone `TrackContent.HostCefSlot` + anti-inondation unifiée 250 ms (`cef_compositor.rs`, `host_cef_slot.rs`, `ui_v2/mod.rs`), streaming audio > 32 Mo avec seek `loadedmetadata` + arrêt `clip.endUs` + reprise `oncanplay` + ancrage `rAF`, pré-validation SHA-256 CEF au boot et suppression des flashs `.fallback-nav` (**1 284 tests PASS**, 0 warning, 3 correctifs d'audit appliqués en `tc_v1.55.1`). | **Validé (Audit cloud + `tc_v1.55.1` livré)** |
