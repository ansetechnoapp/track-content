# Plan Directeur — Motion Craft Evolution : Design Tokens, Composants 30 fps Natifs, Actifs Réels & Son Pro (Lots MC1 → MC2)

Date : 2026-12-23
Statut global : **Lots MC1 (`e20354f1`) & MC2 (`1071e4f1`) VALIDÉS · Micro-polish MC2.1 + Pilote EP01 Hook 0–30 s v2 prêts**
Socle consolidé : `1071e4f1` (6/6 PASS, 2 154 tests Rust PASS, 0 fichier Rust > 200 Ko, 0 UI v2 > 45 Ko, 0 fuite `%TEMP%\tc-mc-cdp-*`).

---

## 1. Bilan des Lots Livrés

| Lot | Périmètre exact | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot MC1** | Cœur Motion Craft 30 fps (5 composants), `DesignTokens`, priorité `is_faceless` Top 3, `captions export-srt` + `word_timings.json` + tolérance 16:9 clean-screen. | `LOT-MC1-SPEC.md` | `LOT-MC1-REPORT.md` | **Validé (`e20354f1`)** |
| **Lot MC2** | 20 glyphes vectoriels intégrés (`brand_logos.rs`), 8/8 composants 30 fps (`stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`), fix nettoyage CDP `%TEMP%` + audit 95 %, refonte `sfx_pack.rs` v2 tactile, `browser capture-target` (`targetRectPx` + `.meta.json`), `editing-studio motion fast-preview` + mesure audio par bus. | `LOT-MC2-SPEC.md` | `LOT-MC2-REPORT.md` | **Validé (`1071e4f1`)** |
| **Micro-polish MC2.1** | Affichage systématique du nom de marque dans `stacked_ui_cards` quand `title != name`, support `logoPath` (logos officiels SVG/PNG depuis disque, avec en-tête XML), cohérence `MIX_CLIPPING` vs `MIX_HOT_PEAK` + `estimatedLufs` K-weighted + `fade_in/fade_out` + alerte `MISSING_AUDIO_FILE` dans `fast_preview.rs`. | Intégré via Auto-Bridge | Validation sur Pilote EP01 v2 | **Livré via Auto-Bridge** |

---

## 2. Prochain Jalon Terrain (Avant Tout Nouvel Outillage)

- **Pilote 30 s v2 d'EP01 BenchLab (`docs/niche-bootstrap/EP01-BENCHLAB-HOOK30-V2-PILOT-SPEC.md`) :** confronter le moteur complet MC1+MC2+MC2.1 à la réalité (0 script HTML jetable, 7 clips Motion Craft 30 fps, 3 captures UI officielles ciblées via `browser capture-target`, mode 16:9 clean-screen SRT sidecar, SFX v2 tactiles et vrai rendu MP4 `fast-preview` écouté et comparé côte à côte avec ByteByteGo, Fireship et CodeHead) **avant** d'assembler les 8 min 50 restantes de l'épisode.
