# Plan Directeur — Motion Craft Evolution : Design Tokens, Composants 30 fps Natifs, Actifs Réels & Son Pro (Lots MC1 → MC2)

Date : 2026-12-22
Statut global : **Lot MC1 validé (`LOT-MC1-REPORT.md`) · Lot MC2 planifié**
Socle consolidé : `5354b89a` (Lots RT1–RT3, UX1–UX6, VS1–VS3, VD1–VD4, PK1, GOV3, `video:scene-media`, QG3 — 6/6 PASS, 0 fichier Rust > 200 Ko, 0 UI v2 > 45 Ko).

---

## 1. Constat Terrain (issu de la comparaison EP01 BenchLab vs ByteByteGo / Fireship / CodeHead)

L'audit image par image des 30 premières secondes des 3 chaînes de référence 100 % faceless (ByteByteGo `-7M4JuxdWwc`, Fireship `bS9R6aCVEzw`, CodeHead `_Wf0NikMyAA`) face au Hook EP01 a mis en évidence le véritable chaînon manquant dans Track Content Desktop : la couche **« Direction Artistique Exécutable & Composants 30 fps Paramétriques »**.

Sans cette couche :
1. `creators references top3` renvoyait des chaînes face-caméra faute de marqueur `is_faceless` dans `creators_radar`.
2. Les agents improvisaient du HTML/CSS/GSAP jetable (avec halos violets IA, boîtes imbriquées dans des boîtes, surligneurs posés dans le vide).
3. En 16:9, `auto_captions.rs` ne savait que brûler un bandeau noir permanent (absent des 3 chaînes de référence), sans export `.srt` natif ni `word_timings.json`.
4. Les 14 SFX de `sfx_pack.rs` étaient de simples bips sinusoïdaux mathématiques posés à la main, inaudibles sous les voix.

---

## 2. Feuille de Route (2 Lots Chirurgicaux)

| Lot | Périmètre exact | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot MC1** | **Cœur Motion Craft 30 fps, Design Tokens, Priorité Faceless & SRT 16:9 :** marqueur `is_faceless` dans `creators_radar` (`select_niche_reference_pack`), `DesignTokens` dans `VisualGrammar` (0 migration SQLite), moteur natif `motion_craft.rs` + runner `studio-motion-craft-render.mjs` avec `DomPreRenderAudit` bloquant + 5 composants paramétriques 30 fps (`kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`) + émission `sfxCues`, `captions export-srt` + `word_timings.json` + tolérance 16:9 clean-screen dans `retention_audit.rs`, mise à jour Skill `visual_production_director`. | `LOT-MC1-SPEC.md` | `LOT-MC1-REPORT.md` | **Validé** |
| **Lot MC2** | **Actifs Réels, Capture UI Ciblée & Son Pro :** 3 derniers composants (`stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`), résolveur local de vrais logos SVG officiels, bouton **Capturer UI & Cibler (`targetRectPx`)** dans le Navigateur CEF intégré (fin des blocages Cloudflare et surligneurs décalés), refonte des SFX organiques tactiles + auto-pose `sfxCues` + Mini-Export Test 30 s avec mesure par bus. | `LOT-MC2-SPEC.md` *(après MC1)* | `LOT-MC2-REPORT.md` | Planifié |
