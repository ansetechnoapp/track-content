# Plan Directeur — Motion Craft Evolution : Design Tokens, Composants 30 fps Ré-éditables, Présence Humaine & Son Pro (Lots MC1 → MC3)

Date : 2026-12-23
Statut global : **Lots MC1 (`e20354f1`) & MC2/MC2.1 (`1071e4f1` / `d787514c`) VALIDÉS · Lot MC3 100 % codé via Auto-Bridge (`skipBuild: true`) — prêt pour passe unique de build & test terrain**
Socle consolidé : `d787514c` (Pilote EP01 Hook 0–30 s v2 livré et écouté + `skipBuild: true` actif dans `scripts/bridge-watch.ps1`).

---

## 1. Bilan des Lots Livrés

| Lot | Périmètre exact | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot MC1** | Cœur Motion Craft 30 fps (5 composants), `DesignTokens`, priorité `is_faceless` Top 3, `captions export-srt` + `word_timings.json` + tolérance 16:9 clean-screen. | `LOT-MC1-SPEC.md` | `LOT-MC1-REPORT.md` | **Validé (`e20354f1`)** |
| **Lot MC2 + MC2.1** | 20 glyphes vectoriels (`brand_logos.rs`) + `logoPath`, 8/8 composants 30 fps (`stacked_ui_cards` nom+titre, `split_verdict_matrix`, `chapter_card_clean`), nettoyage CDP `%TEMP%`, SFX v2 tactiles, `browser capture-target`, `fast-preview` + mesure LUFS/crêtes par bus. | `LOT-MC2-SPEC.md` | `LOT-MC2-REPORT.md` | **Validé (`d787514c`)** |
| **Lot MC3** | **Timeline 100 % Ré-éditable :** persistance recettes SQLite + `.recipe.json` (`motion_craft_recipes.rs`), onglet `Scène` (`InspectorMotionCraftTab.svelte`) dans `StudioInspector.svelte`, CLI/RPC `craft-recipe` & `craft-update` avec Undo + resync SFX. **Présence Humaine Modulaire :** `params.backdrop` (B-roll humain image/vidéo + scrim/blur/Ken Burns), surlignage feutre main levée `hand_drawn` + `handNote`, médaillon Duo/Présentateur `speakerOverlay`, micro-grain organique. **4 Correctifs Pilote :** `click_ui` 120 ms + upgrade SFX v2.1 non destructif, résolution absolue chemins médias + contrôle bloquant `BROKEN_IMAGE`, reconnaissance native Motion Craft dans `retention_audit.rs`, et frontières de mot + `--exact`/`--index` sur `browser capture-target`. | Intégré dans `MASTER-PLAN.md` | En attente passe unique de build | **Code 100 % livré (MC3-1 + MC3-2)** |

---

## 2. Prochaine Passe Unique de Compilation & Validation Terrain
1. Une seule passe `pnpm check` + `pnpm build` (UI v2) + `cargo build` (binaire debug) + `cargo clippy` / `cargo test` sur l'ensemble MC3, puis commit propre MC3.
2. Enrichissement immédiat du pilote Hook 0–30 s d'EP01 *BenchLab* avec la présence humaine (B-roll humain sur P03/P06, médaillon Duo Kore/Fenrir, feutre `hand_drawn` + `handNote` sur P07) et test en direct dans l'onglet **`Scène`** de la timeline.
