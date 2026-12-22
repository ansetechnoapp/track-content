# Plan Directeur — Verrous Anti-Contournement, Top 3 Références Faceless, Anti-Diaporama 30 fps & Skills Motion (Lots QG1 → QG3)

Date : 2026-12-22  
Statut global : **Lots QG1 et QG3 clôturés (`LOT-QG3-REPORT.md`)**  
Socle consolidé : Lots RT1–RT3, UX1–UX6, VS1–VS3, VD1–VD4, PK1, GOV3 et `video:scene-media` (`6fd6b673`, 2 134 tests PASS, 0 fichier Rust > 200 Ko, 0 UI v2 > 45 Ko).

---

## 1. Objectifs Stratégiques

1. **Lot QG1 (Livré & Validé) :**
   - Verrous anti-contournement et anti-skip dans `active_planner` (`min_distinct_visual_assets`, `min_motion_animations`, `min_audio_layers`, `preview_contact_sheet_clean`, `min_recent_niche_references`).
   - Sélecteur déterministe Top 3 références récentes par niche (`creators.references.top3`) + lecture YouTube sans téléchargement dans `Vues du Studio → Comparaison`.
2. **Lot QG2 (Planifié — après validation EP01 BenchLab) :**
   - Primitives Motion paramétriques 1-commande et mode « Interview de Niche ».
3. **Lot QG3 (Priorité Immédiate — issu de l'audit terrain EP01 BenchLab) :**
   - **Éliminer définitivement le « syndrome diaporama PNG » :** interdire qu'une suite d'images PNG fixes sur le Hook 0–30 s puisse obtenir `96/100` en rétention (`SLIDESHOW_HOOK_NO_MOTION`).
   - **Corriger l'ordre Z des sous-titres :** dans `StudioPreviewStage.svelte`, l'index `0` de `comp.tracks` est au-dessus de tous les autres (`trackCount - idx + 2`). `auto_captions.rs::ensure_captions_track` doit insérer/remonter `"Légendes Auto"` à l'index `0` (et non `push`), et `retention_audit.rs` doit sanctionner toute occlusion de légendes (`CAPTIONS_OCCLUDED_BY_VISUAL`) ainsi que tout trou visuel >= 0,5 s pendant l'audio du Hook (`VISUAL_GAP_DETECTED`).
   - **Inscrire les 5 lois du montage faceless 30 fps** (façon ByteByteGo / Fireship / CodeHead) dans la source de vérité Rust des Skills globaux (`visual_production_director` et `ypp_retention_anti_slop_audit`) puis synchroniser `.agents/skills/`.
   - **Ancrer 3 vraies références 100 % faceless** (`ByteByteGo`, `Fireship`, `CodeHead`) dans la niche `BenchLab` (`ch_c79df4bc63454c628e44a7ad84c3f297`) pour que `creators references top3` ne renvoie plus uniquement des chaînes face-caméra.

---

## 2. Feuille de Route

| Lot | Contenu | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot QG1** | Verrous anti-contournement/anti-skip dans `active_planner`, Top 3 références récentes (`creators_radar`) et comparaison YouTube sans téléchargement. | `LOT-QG1-SPEC.md` | `LOT-QG1-REPORT.md` | **Validé** |
| **Lot QG3** | Verrous `SLIDESHOW_HOOK_NO_MOTION`, `CAPTIONS_OCCLUDED_BY_VISUAL`, `VISUAL_GAP_DETECTED` dans `retention_audit.rs`, fix Z-order `ensure_captions_track`, Skills 30 fps (`visual_production_director` + `ypp_retention_anti_slop_audit`) et ajout des 3 références 100 % faceless dans BenchLab. | `LOT-QG3-SPEC.md` | `LOT-QG3-REPORT.md` | **Validé** |
| **Lot QG2** | Primitives Motion paramétriques 1-commande et assistant interactif « Interview de Niche ». | `LOT-QG2-SPEC.md` *(après EP01)* | `LOT-QG2-REPORT.md` | Planifié |
