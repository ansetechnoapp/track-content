# Plan Directeur — Motion Craft Evolution : Design Tokens, Manipulation Directe (Voie 1 + Voie 2), Présence Humaine & Son Pro (Lots MC1 → MC4)

Date : 2026-12-23
Statut global : **Lots MC1 (`e20354f1`), MC2 (`d787514c`) & MC3 (`1d781545`) VALIDÉS · Lot MC4 (Voie 1 + Voie 2) 100 % livré via Auto-Bridge (`skipBuild: true`) — prêt pour la passe unique de build**

---

## 1. Bilan des Lots Livrés

| Lot | Périmètre exact | Statut |
| :--- | :--- | :--- |
| **Lot MC1** | Cœur Motion Craft 30 fps (5 composants), `DesignTokens`, priorité `is_faceless` Top 3, `captions export-srt` + `word_timings.json` + tolérance 16:9 clean-screen. | **Validé (`e20354f1`)** |
| **Lot MC2 + MC2.1** | 20 glyphes vectoriels (`brand_logos.rs`) + `logoPath`, 8/8 composants 30 fps, nettoyage CDP `%TEMP%`, SFX v2 tactiles, `browser capture-target`, `fast-preview` + mesure LUFS/crêtes par bus. | **Validé (`d787514c`)** |
| **Lot MC3** | Recettes Motion Craft SQLite + `.recipe.json`, onglet `Scène` dans l'Inspecteur, présence humaine (`backdrop`, `hand_drawn`, `speakerOverlay`), fix `click_ui` 120 ms + upgrade SFX v2.1 non destructif, contrôle `BROKEN_IMAGE`, reconnaissance native `retention_audit`, `--exact`/`--index` sur `browser capture-target`. | **Validé (`1d781545`)** |
| **Lot MC4 (Voie 1 + Voie 2)** | **Voie 2 — Scène Vivante Interactive sur le Lecteur (`PreviewMotionCraftLiveLayer.svelte` + `StudioPreviewStage.svelte` + `preview_html` / `save_recipe`) :** glisser-déposer direct de chaque boîte (`boxOffsets` WYSIWYG), double-clic d'édition texte sur place, déplacement/redimensionnement direct du surligneur UI (`targetRectPx`), note feutre P07 placée au-dessus du cercle, synchronisation MP4 1 clic.<br>**Voie 1 — Éclatement 1-clic en Calques Natifs (`motion_craft_unpack.rs` + `craft-unpack` CLI/RPC + boutons lecteur & Inspecteur) :** conversion instantanée en vrais `ImageClip`, `TextClip` et `GraphicClip` manipulables à 60 fps + détection `source_path` dans `StudioInspector.svelte` + timeouts longs `ipc.ts`. | **Code 100 % livré (MC4-1 + MC4-2) · Prêt pour passe unique de build** |
