# Plan Directeur — Motion Craft & LiveScene v1 : Agent HyperFrames × Expérience Humaine Canva · Figma · DaVinci Resolve (Lots MC1 → LS3)

Date : 2026-12-23
Statut global : **MC1–MC4.1 VALIDÉS · Lots LS1, LS2 & LS3 100 % livrés sur disque via Auto-Bridge (`skipBuild: true`) — prêts pour l'unique passe finale de build, clippy et tests**

---

## 1. Bilan Complet de l'Architecture Livrée

| Lot | Périmètre exact | Statut |
| :--- | :--- | :--- |
| **MC1 → MC4.1** | 8 composants 30 fps, `DesignTokens`, 20 glyphes + `logoPath`, SFX v2.1, `browser capture-target` (`--exact`/`--index`), `fast-preview` + mesure LUFS/crêtes par bus, recettes SQLite + `.recipe.json`, présence humaine (`backdrop`, `hand_drawn`, `speakerOverlay`), éclatement Voie 1 sans chevauchement. | **Validés (`54c8dea0`)** |
| **Lot LS1** | **Moteur LiveScene v1 :** `live-scene-runtime.js` embarqué (cadre Figma 8 poignées + rotation + guides magnétiques + double-clic texte/chiffre + timing/presets entrée-sortie + éléments ajoutés `+Texte/+Badge/+Flèche/+Image`), 9e composant **`custom_html` (HTML/CSS/SVG + GSAP 3.14.2 local façon HyperFrames)**, persistance `sceneOverrides` intégrée au hash SHA-256, `list_live_scenes`, `bake_dirty` et **auto-bake transparent** dans `fast_preview`. | **Livré (`tc_v1.169.0`)** |
| **Lot LS2** | **1 Seule Vérité Vivante 60 fps & Inspecteur Figma :** store `motionCraftLive.svelte.ts` avec cache multi-scènes + Undo/Redo (`Ctrl+Z`/`Ctrl+Y`) + mutations DOM instantanées via `postMessage` (0 rechargement d'`iframe`), rendu live permanent dans `StudioPreviewStage.svelte` (sélectionné, désélectionné ou en lecture, **0 bouton manuel Synchroniser MP4**), `LiveSceneElementInspector.svelte` contextuel + éditeur `custom_html` dans `InspectorMotionCraftTab.svelte`. | **Livré (`tc_v1.170.0`)** |
| **Lot LS3** | **Atelier `◈ Scène` dans `Motion & Vector` (DaVinci Edit ↔ Fusion) :** 3e onglet `◈ Scène` + double-clic direct depuis la timeline principale (`TimelineTracksArea.svelte`) + fil d'Ariane `← Montage principal`, **Arbre des calques Figma** (`LiveSceneLayersPanel.svelte`), **Sous-timeline adaptée avec vraie forme d'onde voix off + marqueurs SFX + barres d'éléments glissables/rognables** (`LiveSceneTimelinePanel.svelte`), **auto-bake transparent sur `studio.composition.export`**, parité SSOT/CI et mise à jour du skill `visual_production_director`. | **Livré (`tc_v1.171.0`) · Prêt pour passe unique de build** |
