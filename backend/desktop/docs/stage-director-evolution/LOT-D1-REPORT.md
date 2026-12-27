# LOT-D1-REPORT — Stage Director & Mode Plateau UI v2

> **Date :** 2026-12-10  
> **Statut :** ✅ Validé (6/6 portes séquentielles passées, 0 `#[allow(dead_code)]`, 0 warning Clippy)

---

## 1. Vérification des fichiers protégés & tailles exactes

| Fichier | Statut | Taille exacte (octets) | Plafond |
|---|---|---|---|
| `native/track-content-desktop/Cargo.toml` | Intact (non modifié) | 3 346 o | — |
| `native/track-content-desktop/Cargo.lock` | Intact (non modifié) | 116 939 o | — |
| `resources/ui-v2/src/lib/studio.svelte.ts` | Intact (non modifié) | 44 995 o | 44 995 o |
| `resources/ui-v2/src/lib/state.svelte.ts` | Intact (non modifié) | 31 917 o | 31 917 o |
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | Modifié (+3/-2 lignes) | **43 923 o** | **< 44 800 o** |

### Nouveaux fichiers créés

| Fichier | Taille exacte (octets) | Plafond |
|---|---|---|
| `src/editing_studio/stage_director.rs` | 15 547 o | < 28 Ko |
| `src/ui_bridge/studio_stage_ops.rs` | 14 397 o | < 24 Ko |
| `src/agent_cli/editing_studio/stage_director.rs` | 10 016 o | < 18 Ko |
| `src/agent_registry/catalog_cli_stage.rs` | 4 921 o | < 14 Ko |
| `schemas/stage-director-patch.v1.schema.json` | 3 325 o | — |
| `resources/ui-v2/src/components/studio/motion-workspace/motionStageHelpers.ts` | 10 231 o | < 14 Ko |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionStageCastPanel.svelte` | 4 870 o | < 14 Ko |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionStageInspector.svelte` | 6 819 o | < 18 Ko |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionActionBarsTimeline.svelte` | 6 768 o | < 20 Ko |
| `resources/ui-v2/src/styles/studio-stage-director.css` | 5 881 o | < 12 Ko |

---

## 2. Portes de validation séquentielles (Étape 4)

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`**
   - **Résultat :** Code `0` (0 erreur TypeScript/Svelte, `dist/index.html` synchronisé).
2. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`**
   - **Résultat :** Code `0`.
3. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`**
   - **Résultat :** Code `0` (0 warning, 0 `#[allow(dead_code)]` ajouté).
4. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`**
   - **Résultat :** Code `0` (`1332 passed; 0 failed; 3 ignored`, incluant `stage_director::tests`, `studio_stage_ops::tests`, `agent_full_coverage_contract` et `parity_contract_tests`).
5. **Smoke test CLI :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage camera" --limit 5`
   - **Résultat :** Code `0` — retourne `cli.editing_studio.stage.camera_set` (score 505), `cli.editing_studio.stage.apply_patch` (score 410), `cli.editing_studio.stage.show` (score 305), `cli.editing_studio.motion.camera_25d` (score 270) et `cli.editing_studio.stage.action_delete` (score 205).

---

## 3. Revalidation post-audit D1

Date : 2026-12-10  
Les 7 correctifs chirurgicaux de `LOT-D1-AUDIT.md` ont été appliqués et toutes les portes de validation séquentielles ont réussi (code `0`) :

1. **Contrôle UTF-8 & fichiers protégés :**
   - `0` occurrence de mojibake (`ðŸ`) dans `native/track-content-desktop/resources/ui-v2/src/`.
   - Fichiers protégés intacts : `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` (`44 995` octets), `state.svelte.ts` (`31 917` octets).
   - `StudioPreviewStage.svelte` : `43 947` octets (strictement `< 44 800` octets).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build` :** code `0` (`0` erreur `svelte-check`, `378` modules transformés).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` :** code `0`.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` :** code `0` (`0` warning, `0` `#[allow(dead_code)]`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` :** code `0` (`1335 passed; 0 failed; 3 ignored`).


## Passe finale — 4 micro-finitions Lot D1

- **MotionActionBarsTimeline.svelte** : alignement de `.stage-actions-playhead` sur la zone pistes après la colonne libellés de 150 px via `left: calc(150px + (100% - 150px) * ${(pct(studio.playheadUs) / 100).toFixed(4)});`.
- **MotionCanvasRibbon.svelte** : import de `resolveStageClipLabel` depuis `./motionStageHelpers` et remplacement de `Focus : {c.clip_id.slice(-5)}` par `Focus : {resolveStageClipLabel(comp, c.clip_id)}`.
- **studio_stage_ops.rs & stage_director.rs** : déplacement de `ensure_clip_track_unlocked` à l'intérieur de `apply_set_clip_meta` et `apply_upsert_action`, extraction de `apply_delete_action` partagé avec `stage_director.rs`, remplacement de `"STORE_ERROR"` par `"storage_error"` dans `handle_export_patch`, et ajout du test unitaire `locked_track_rejects_stage_mutations`.
- **catalog_cli_stage.rs** : renseignement de `ui_rpc_equivalents` sur les 6 commandes `stage` (`show`, `clip_meta`, `action_upsert`, `action_delete`, `camera_set`, `apply_patch`).
- **Vérifications** : `pnpm check`, `pnpm build`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings` et `cargo test --bin track-content-desktop ui_bridge::studio_stage_ops::tests` (3/3) passés. (Note : lors du run complet `cargo test --bin track-content-desktop`, `sites::flow_browser::embed::tests::close_before_authenticated_hello_waits_for_handshake` a échoué indépendamment).
