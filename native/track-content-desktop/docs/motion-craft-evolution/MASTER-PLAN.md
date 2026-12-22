# Plan Directeur — Motion Craft Evolution : Design Tokens, Composants 30 fps Natifs, Actifs Réels & Son Pro (Lots MC1 → MC2)

Date : 2026-12-22
Statut global : **Lot MC1 Validé (`e20354f1`) · Lot MC2 Validé (`LOT-MC2-REPORT.md`)**
Socle consolidé : `e20354f1` (Lots RT1–RT3, UX1–UX6, VS1–VS3, VD1–VD4, PK1, GOV3, `video:scene-media`, QG3, CEF `64a70d7d`, MC1 `e20354f1` — 6/6 PASS, 2 148 tests Rust PASS, 0 fichier Rust > 200 Ko, 0 UI v2 > 45 Ko).

---

## 1. Constat Terrain (issu de la comparaison EP01 BenchLab vs ByteByteGo / Fireship / CodeHead)

L'audit image par image des 30 premières secondes des 3 chaînes de référence 100 % faceless (ByteByteGo `-7M4JuxdWwc`, Fireship `bS9R6aCVEzw`, CodeHead `_Wf0NikMyAA`) face au Hook EP01 a établi les 2 lots de la couche **« Direction Artistique Exécutable & Composants 30 fps Paramétriques »** :

1. **Lot MC1 (Validé dans `e20354f1`) :**
   - Priorité 100 % faceless dans `creators_radar` (`is_faceless`, `creators set-faceless`, Top 3 BenchLab 100 % faceless).
   - `DesignTokens` exécutables dans `NicheStyleProfile::visual_grammar` (preset mat BenchLab sans halos néon IA).
   - Moteur natif Motion Craft 30 fps (`motion_craft.rs` + `studio-motion-craft-render.mjs` + `DomPreRenderAudit` bloquant + cache SHA-256 + `sfxCues`), 5 premiers composants paramétriques, `captions export-srt` + `word_timings.json` + tolérance 16:9 clean-screen.
2. **Lot MC2 (Validé — `LOT-MC2-SPEC.md`) :**
   - **Actifs réels :** bibliothèque locale de **20 vrais logos vectoriels SVG** (`brand_logos.rs`) injectés automatiquement dans tous les composants + **3 derniers composants 30 fps (`8/8`)** (`stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`).
   - **Correctifs runner MC1 :** nettoyage garanti de `%TEMP%\tc-mc-cdp-*` sous Windows + dernier instant `DomPreRenderAudit` à `95 %` de `durationSec`.
   - **Son Pro (`sfx_pack.rs` v2) :** synthèse multi-couches tactile (transitoire 0,3 ms, filtre biquad, saturation douce, normalisation `-1,5 dBFS`, `room_tone_doc` rose `-30 dBFS`) avec régénération automatique `.sfx-version`.
   - **Capture UI ciblée (`browser capture-target`) :** capture `1920×1080` via CEF intégré + mesure DOM exacte `targetRectPx` enregistrée dans `<capture>.meta.json` (lue automatiquement par `ui_zoom_spotlight`).
   - **Mini-Export Test rapide (`editing-studio motion fast-preview`) :** rendu FFmpeg rapide d'une plage (`0–30 s`) avec **mesure audio réelle par bus** (`voiceover`, `effect`, `music`, `mix`) pour écouter le vrai mix sans flash `Chargement...`.

---

## 2. Feuille de Route

| Lot | Périmètre exact | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot MC1** | Cœur Motion Craft 30 fps (5 composants), `DesignTokens`, priorité `is_faceless` Top 3, `captions export-srt` + `word_timings.json` + tolérance 16:9 clean-screen. | `LOT-MC1-SPEC.md` | `LOT-MC1-REPORT.md` | **Validé (`e20354f1`)** |
| **Lot MC2** | 20 logos SVG (`brand_logos.rs`), 3 derniers composants (`8/8`), fix nettoyage CDP `%TEMP%` + audit 95 %, refonte `sfx_pack.rs` v2 tactile, `browser capture-target` (`targetRectPx` + `.meta.json`), `editing-studio motion fast-preview` + mesure audio par bus. | `LOT-MC2-SPEC.md` | `LOT-MC2-REPORT.md` | **Validé** |
