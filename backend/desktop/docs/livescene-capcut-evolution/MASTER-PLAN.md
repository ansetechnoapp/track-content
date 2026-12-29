# Plan Directeur — Évolution LiveScene & Parité CapCut (`Lots 1 → 4`)

Date : 2026-12-29  
Statut global : **CLÔTURÉ · VALIDÉ (6/6 Gate PASS, 2 697 tests Rust + 10/10 navigateur réel)**  
Autorité : Décisions d'architecture verrouillées entre l'architecte Cloud et l'agent local (`UNPACK-LAYERS-AND-LIVESCENE-LOCAL-OPINION.md`).

---

## 1. Décisions Architecturales Verrouillées (D1 → D6)

| ID | Décision | Choix retenu | Statut Code |
| :--- | :--- | :--- | :--- |
| **D1** | **Sort d'« Éclater en calques » & `Recuire MP4`** | Suppression atomique complète des 13 points d'accroche (`motion_craft_unpack.rs`, RPC `studio.motion.craft.unpack_layers`, CLI `craft-unpack`, schéma, catalogue, tests de parité, store & UI) + retrait du bouton manuel `Recuire MP4` dans `PreviewFloatingContextBar.svelte`, remplacé par `◈ Sous-timeline` et `Cadre global`. | **Livré (`tc_v1.230.0` → `1.230.2`)** |
| **D2** | **Support `SVGElement` & `WorkflowPipelineFlow`** | `isSceneElement` (HTML + SVG) sur 9 gardes dans `live-scene-runtime.js`, `transform-box: fill-box; transform-origin: center`, couleur `fill`, édition inline `<text>` SVG par `<input>` HTML positionné, et nœuds `WorkflowPipelineFlow` annotés `data-tc-id="wf_node_${i}"` + `data-mc-text-path`. | **Livré (`tc_v1.230.3`)** |
| **D3** | **Option C+ — Focus Scène *in-place* dans `Montage vidéo`** | Double-clic ou `◈ Sous-timeline` ouvre `LiveSceneTimelinePanel.svelte` sur place dans la zone basse de `Montage vidéo` avec fil d'Ariane `← Montage principal › ◈ <Nom>`, retour `Échap`, alignement `sourceInSec` / `sceneDurationSec` après `Ctrl+B`, badge `◈ Scène`, et extension `trim-right` jusqu'à `20 s`. | **Livré (`tc_v1.231.0` + `1.235.0` ; + 8 lignes `composition.rs` en passe finale)** |
| **D4** | **Vraie parité CapCut `Grouper (Ctrl+G)` / `Séparer (Ctrl+Maj+G)`** | Remontée au 1er niveau du clic droit, nouveau module `editing_studio/linked_groups.rs`, dissolution complète sur `Séparer`, sélection/suppression solidaires (`Alt+Clic` pour isoler), `Ctrl+B` en 2 groupes gauche/droite indépendants, groupement auto des sous-projets insérés, et renommage `Null Object` → `Objet nul / Parent 2D`. | **Livré (`tc_v1.232.0` → `1.235.0`)** |
| **D5** | **Règle d'or Natif transparent vs `LiveScene` plein cadre** | Habillages transparents sur B-roll → `TextClip`/`GraphicClip` natifs groupés `Ctrl+G`. Scènes motion plein cadre → `LiveScene` (~8–20/vidéo). Mis à jour dans `catalog_live_scenes.rs`, `visual_production_director.{md,json}` et `12-echelle-creative-agents.md`. | **Livré (`tc_v1.233.0` → `1.233.1`)** |
| **D6** | **Three.js 0.180.0 opt-in dans `custom_html`** | `params.useThree: true` injecte hors-ligne `three.module.min.js` via Blob ES module + boot synchronisé `__tcWaitForThree` + hook `window.__tcOnSeek(t)` + surcouche HTML/SVG `[data-tc-id]` obligatoire (zéro coût sur les scènes sans 3D). | **Livré (`tc_v1.230.3` + `1.231.0` + `1.235.0`)** |

---

## 2. Porte de Validation Finale Unique (Agent Local)

1. Compléter la garde `20_000_000` µs pour `motion_craft_recipes` dans `composition.rs` (et `parity_contract_tests.rs` pour `src/editing_studio/linked_groups.rs`).
2. `git grep` anti-résidus `unpack_layers|craft-unpack|motion_craft_unpack|unpackToNativeLayers` → **0 hit** hors `docs/`.
3. `pnpm --dir frontend/desktop-ui check` (0 erreur) & `pnpm --dir frontend/desktop-ui build`.
4. `cargo clippy --bins --tests -- -D warnings` (0 warning) & `cargo test --bin track-content-desktop` (`linked_groups`, `motion_craft`, `studio_timeline_ops`, `subprojects`, `parity_contract_tests`, `agent_registry`, `schemas`, `no_unprotected_commands`).
5. `node --test backend/desktop/tests/live-scene-engine-fidelity.test.mjs` (enrichi des essais SVG + Three.js opt-in).
6. Rédaction de `backend/desktop/docs/livescene-capcut-evolution/FINAL-VERIFICATION-REPORT.md`.
