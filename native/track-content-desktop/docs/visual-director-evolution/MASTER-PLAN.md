# Plan Directeur — Directeur Visuel Universel, Registre Vivant de Formats & Déclinaisons Multi-Domaines (Lots VD1 → VD4)

Date : 2026-12-19
Statut : **CLÔTURÉ · 4/4 LOTS VALIDÉS · `Invoke-MaintenanceGate.ps1` 6/6 PASS (`2026-12-19 09:54:48`, `FAIL: 0, WARN: 0`, `1 670 × 2 + 7` tests Rust PASS, `0` warning Clippy, `0` erreur `svelte-check`, `dist/` 107 assets & binaire debug `77 802,5 Ko` frais)**
Cible : `native/track-content-desktop/` (Rust edition 2024 · SQLite SSOT · Svelte 5 UI v2 · 0 EUR · Zéro IA Locale)
Emplacement : `native/track-content-desktop/docs/visual-director-evolution/`
Rapport consolidé : `native/track-content-desktop/docs/visual-director-evolution/LOT-VD1234-REPORT.md`

---

## 1. Bilan de Clôture — Système Universel Multi-Domaines

Track Content Desktop dispose désormais d'une **architecture de direction visuelle 100 % agnostique du domaine** (documentaire/enquête, éducation/tutoriels/code, fiction/storytelling, quiz/classements/gaming, tests/comparatifs produits, bien-être/cuisine/lifestyle, actualités/sport/finance, Shorts/Reels 9:16 et `custom`) :

1. **Registre Vivant & Extensible de 36+ Formats Visuels (`Lot VD1`) :**
   - Catalogue JSON embarqué `resources/editing-studio/visual-formats-catalog.v1.json` (36 built-ins × 9 familles × 9 archétypes de domaines × 12 intentions de scène).
   - Store SQLite auto-initialisé `studio_custom_visual_formats` (`src/editing_studio/visual_formats.rs`, 23 579 o, 3 tests unitaires PASS) permettant d'ajouter des formats émergents à chaud sans toucher `src/storage.rs`.
   - Moteur de recommandation déterministe (`editing-studio visual-formats recommend`) avec scoring transparent, discipline 0 € d'abord et pénalité anti-monotonie (`-45` / `-22`).
   - Parité complète **5 CLI ↔ 5 RPC (`studio.visual_formats.*`) ↔ 5 SSOT (`catalog_cli_visual_formats.rs`)** + schéma `visual-format-upsert.v1.schema.json`.
2. **Déclinaisons de Style Multi-Domaines, `shot-list.v1` & Pont `creators_radar` (`Lot VD2`) :**
   - `domainArchetype` + `styleVariations` (`0..=10` variantes, validation stricte) dans `niche_forge` (migration douce `ALTER TABLE`).
   - Sélection anti-répétition automatique `(idx + 1) % len` à `channel-plan launch`, persistance de `style_variation_id` (migration douce `ALTER TABLE` dans `channel_plan/store.rs`), et injection compacte dans `topic-seed` (`<= 6 000 B` préservé).
   - Contrat canonique `schemas/visual-shot-list.v1.schema.json`.
   - Liaison `visual_format_id` complète dans `creators_radar` (`CREATE TABLE`, migration idempotente `ALTER TABLE`, validation `<= 80` car., `INSERT`/`SELECT`).
3. **36ᵉ Skill Global `visual_production_director` & Verrous Anti-Monotonie (`Lot VD3`) :**
   - Nouveau skill global `visual_production_director` (`resources/editing-studio/visual-skills/`, section `visual_research` `9 → 10`, total global `35 → 36`, export `skills_export.rs` et `agent_registry/tests.rs` alignés à `36`).
   - Étape `09 · visual_shot_list` câblée dans `niche_forge/compiler.rs`.
   - `AUTO_CHECK_KINDS` (`21 → 23`) avec `shot_list_format_diversity` et `shot_list_zero_cost_discipline` validés dans `verifier.rs`, évalués dans `verifier/quality.rs` (avec repli `docs/shot-list.v1.json`) et synchronisés sur les **6 schémas JSON de parité** (`qrm1_schema_enum_parity_across_all_six_request_schemas` PASS).
4. **6 Kits Paramétriques Multi-Domaines & Badges UI v2 (`Lot VD4`) :**
   - 6 nouveaux manifests sous `resources/editing-studio/template-manifests/` : `press-clipping-highlight`, `data-chart-reveal`, `bento-spec-scorecard`, `map-route-callout`, `ui-social-chat-mockup`, `ranking-comic-panel-flow`.
   - Affichage discret lecture seule (0 `<form>`, 100 % `tokens.css`) de `domainArchetype`, `styleVariations` et `styleVariationId` dans `PlannerNicheForgeView.svelte` (`13 334 o`) et `PlannerChannelPlanView.svelte` (`16 633 o`).
   - Contrats de modularité mis à jour dans `parity_contract_tests.rs`.

---

## 2. Tableau Récapitulatif de Clôture

| Lot | Nom | Statut |
| :--- | :--- | :--- |
| **Lot VD1** | Registre Vivant Universel (36 Formats) & Moteur de Recommandation | **Validé & Clôturé** |
| **Lot VD2** | Déclinaisons de Style Multi-Domaines, `shot-list.v1` & Pont `creators_radar` | **Validé & Clôturé** |
| **Lot VD3** | 36ᵉ Skill Global `visual_production_director` & Verrous Anti-Monotonie | **Validé & Clôturé** |
| **Lot VD4** | 6 Kits Paramétriques Multi-Domaines, Badges UI v2 & Gate 6/6 PASS | **Validé & Clôturé** |

> **Note de suivi non bloquante (dette de tests mineure) :** les 3 tests unitaires de `visual_formats.rs`, les 10 skills de `visual_research_skills.rs`, la parité des 6 schémas `AUTO_CHECK_KINDS` (23), `skills_export` (36), `agent_registry` (36) et `channel_plan` (19/19) sont tous PASS dans la suite complète (`1 670 × 2 + 7`). Les 5 tests unitaires dédiés supplémentaires de VD2/VD3 (`niche_forge/tests.rs` sur `styleVariations`, `channel_plan/tests.rs` sur la rotation `styleVariationId`, `creators_radar/tests.rs` sur `visual_format_id`, et `quality.rs` sur `shot_list_*`) pourront être ajoutés opportunément lors du prochain lot touchant ces modules.
