# Plan Directeur — Verrous Anti-Contournement, Top 3 Références Récentes par Niche, Comparaison YouTube Sans Téléchargement & Skills Motion Paramétriques (Lots QG1 → QG2)

Date : 2026-12-15  
Statut global : **EN COURS — Lot QG1 prêt pour implémentation (`LOT-QG1-SPEC.md`)**  
Socle consolidé : Lots RT1–RT3, UX1–UX5, VS1–VS2 clôturés (0 fichier Rust > 200 Ko · 0 UI v2 > 45 Ko · 0 fichier protégé touché).

---

## 1. Objectifs Stratégiques

1. **Empêcher définitivement un agent local de contourner ou sauter les étapes (`active_planner`) :**
   - Interdire le contournement de `max_static_span_sec` par simple découpe (`split`) d'une même image fixe sans mouvement réel, et ignorer les pistes masquées (`visible == false`).
   - Interdire à un agent de sauter (`skip_step`) une étape obligatoire ou munie d'`auto_checks` sans validation humaine explicite, et verrouiller l'ordre strict (`step_id == plan.current_step_id`).
   - Ajouter des `auto_checks` Rust infalsifiables mesurés directement sur la vraie `Composition` SQLite et le Hub Créateurs :
     - `min_distinct_visual_assets` (interdit de recycler 2–3 images),
     - `min_motion_animations` (exige de vrais keyframes ou `stage_actions` ou variations caméra — fin du mode diaporama statique),
     - `min_audio_layers` (exige voix + habillage/SFX distincts),
     - `preview_contact_sheet_clean` (exige une planche-contact `preview capture` récente avec `missing_asset_count == 0` et `visible_script_text_overlay_frames == 0`),
     - `min_recent_niche_references` (garantit `>= 3` vidéos récentes performantes sélectionnées pour la niche).
2. **Sélection automatique d'au moins 3 vidéos récentes de référence par niche (`creators_radar`) :**
   - Algorithme déterministe multi-critères (`creators.references.top3` CLI + RPC + SSOT) :
     - **Récence :** publiées dans les **90 derniers jours** (repli progressif signalé à **180 jours** uniquement si `< 3` vidéos disponibles),
     - **Format long :** `is_short == false` et `duration_sec >= 240` (4 min minimum),
     - **Preuve de succès :** score combiné `outlier_ratio`, `view_count`, fraîcheur et vélocité (`growth_velocity_score`),
     - **Diversité Tri-Pôles (anti-clonage) :** 3 créateurs distincts en priorité répartis sur les 3 pôles (`1 × local_leaders` + `1 × us_vanguard` + `1 × rising_challengers`).
3. **Lecture directe des 3 références YouTube dans `Vues du Studio → Comparaison` SANS téléchargement :**
   - Extension de `studio.comparison.catalog` avec la catégorie `niche_youtube_references` (Top 3 auto-sélectionnées de la niche + vidéos `to_study` / `outliers`).
   - Support natif du lecteur `youtube-nocookie.com/embed/{id}?enablejsapi=1` dans `ReferenceSlotCard.svelte` + bouton 1-clic **« Charger Top 3 Niche »** dans `StudioComparisonView.svelte` + pilotage Play/Pause/Mute/Seek par `postMessage` sans télécharger un seul mégaoctet.
4. **Lot QG2 (Suite inspirée des meilleures pratiques Motion & Rétro-Ingénierie) :**
   - Primitives Motion paramétriques 1-commande dans HyperFrames / `editing-studio motion` : `graph` (courbe/compteur auto-animé), `map_route` (carte avec itinéraire animé), `breakdown` (vue éclatée légendée), `minimal_graphics` (infographie épurée) ;
   - Mode **Interview de Niche (« Grill Me »)** dans la Forge de Niche + extraction de planches de référence multi-frames sur les 3 vidéos gagnantes de la niche.

---

## 2. Feuille de Route

| Lot | Contenu | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot QG1** | Verrous anti-contournement/anti-skip dans `active_planner`, sélecteur déterministe Top 3 références récentes par niche (`creators_radar`), et lecture YouTube sans téléchargement dans `Vues du Studio → Comparaison`. | `LOT-QG1-SPEC.md` | `LOT-QG1-REPORT.md` | **Prêt pour implémentation** |
| **Lot QG2** | Primitives Motion paramétriques 1-commande (`graph`, `map_route`, `breakdown`, `minimal_graphics`), pack de frames de référence multi-vidéos et assistant interactif « Interview de Niche ». | `LOT-QG2-SPEC.md` *(après audit QG1)* | `LOT-QG2-REPORT.md` | Planifié |
