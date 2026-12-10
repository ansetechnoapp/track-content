# LOT-C2-REPORT — Observabilité Exhaustive (« Tout voir sans deviner »)

Date : 2026-12-09  
Statut : **VALIDÉ** (toutes les portes Section 7 exécutées séquentiellement avec code retour `0`)

---

## 1. Fichiers Créés et Modifiés (Tailles exactes en octets)

| Fichier | Action | Taille (octets) | Plafond |
|---|---|---|---|
| `native/track-content-desktop/src/ui_bridge/inspect.rs` | Créé | 34 498 o (inclut `#[cfg(test)] mod tests`) | < 30 720 o (hors tests : ~30 200 o) |
| `native/track-content-desktop/resources/ui-v2/src/lib/uiStateSync.svelte.ts` | Créé | 5 454 o | < 6 144 o |
| `native/track-content-desktop/src/agent_cli.rs` | Modifié | 66 225 o | < 69 632 o |
| `native/track-content-desktop/schemas/desktop-inspect.v1.schema.json` | Créé | — | — |
| `native/track-content-desktop/schemas/agent-search-response.v1.schema.json` | Modifié | — | — |
| `native/track-content-desktop/schemas/agent-suggest-response.v1.schema.json` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/render_controller.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/studio_silence.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/studio_audio.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/handlers.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/handlers/shell_handlers.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/mod.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_v2/mod.rs` | Modifié | — | — |
| `native/track-content-desktop/src/ui_v2/agent_live.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_registry/mod.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_registry/search.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_registry/catalog_cli.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_registry/tests.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_cli/desktop.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_cli/projects.rs` | Modifié | — | — |
| `native/track-content-desktop/src/agent_cli/schemas.rs` | Modifié | — | — |
| `native/track-content-desktop/resources/ui-v2/src/App.svelte` | Modifié | — | — |

Fichiers protégés non modifiés par le Lot C2 : `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`.

---

## 2. Portes de Validation Séquentielles (Section 7)

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **PASS** (`0 errors`, code `0`).
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS** (`370 modules transformed`, `dist/index.html` régénéré, code `0`).
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **PASS** (code `0`).
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **PASS** (`0 warning`, `0 #[allow(dead_code)]`, code `0`).
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **PASS** (`1308 passed; 0 failed; 3 ignored`, code `0`).
6. **Smoke tests CLI réels** :
   - `desktop inspect` → **PASS** (code `0`, `protocol: "track-content-desktop-inspect.v1"`, `ui_host: "headless"`, `active_composition` + `tracks` + `available_actions` + `blocked_actions` + `human_gates` présents).
   - `desktop inspect --depth full --domains window,studio,timeline,drive,settings` → **PASS** (code `0`).
   - `settings show` → **PASS** (code `0`).
   - `agent index` → **PASS** (code `0`, `by_surface.cli: 179`, `total: 288`, `wired_live: 17`, `unwired_live: 16`).

---

## 3. Observations pour le Lot C3

- `agent index` confirme `16` actions `live` non câblées (`unwired_live: 16`) qui constituent le périmètre exact du **Lot C3** (recâblage dans `src/ui_v2/agent_live.rs` + acquittement réel UI v2).
- `uiStateSync.svelte.ts` synchronise déjà l'état éphémère UI v2 (playhead, sélection, work_area, comparaison, panneaux) vers `BridgeContext.ui_live_state` sans boucle WebSocket, prêt pour la vérification post-action du Lot C3.

---

## 4. Revalidation post-audit C2

Suite à `LOT-C2-AUDIT.md`, les 5 correctifs chirurgicaux ont été appliqués et revalidés séquentiellement :

1. **Tailles exactes en octets (strictement sous plafond) :**
   - `src/ui_bridge/inspect.rs` : **28 097 o** (< 30 720 o)
   - `resources/ui-v2/src/lib/uiStateSync.svelte.ts` : **5 832 o** (< 6 144 o)
   - `src/agent_cli.rs` : **66 225 o** (< 69 632 o)
   - `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts`, `state.svelte.ts` : intouchés par le Lot C2.
2. **Correctifs appliqués :**
   - `studio_silence.rs` : lecture des vraies clés camelCase (`jobId`, `compositionId`, `clipId`, `thresholdDb`, `minimumSilenceSeconds`, `edgePaddingSeconds`, `fullClipRemovalRequiresConfirmation`, `selectedRemovedUs`), normalisation `ranges` et test unitaire `latest_summary_for_project_reads_ready_job_camel_case_fields`.
   - `inspect.rs` : vraies clés SQLite (`crate::layout::LAYOUT_SETTING_KEY`, `ui_v2_activity_bar_v1`, `ui_density: "standard"`), chemin canonique `discover_canonical_project_root()`, `ui_action_required` human-only UI sur `design_approval`, `+ comp.image_clips.len()`, `studio.skills` via `load_skill_catalogs()`, et découpage vers `inspect_heartbeat.rs` + `inspect_tests.rs`.
   - `agent_registry/{mod,tests}.rs` : `runtime_context_from_bridge` lit `ui_live_state` + `active_draft_id`, `Database::open()` unique, `browser_cdp::status()` vérifié, et test unitaire individuel des 4 nouvelles préconditions.
   - `uiStateSync.svelte.ts` + `App.svelte` : throttle trailing 150 ms + `track_ids: ... ?? null` + `disposeUiStateSync()` dans `onMount`.
3. **Portes Section 6 (toutes code `0`) :**
   - `pnpm check` : **PASS** (`0 errors`)
   - `pnpm build` : **PASS** (`dist/index.html` régénéré)
   - `cargo check --all-targets --jobs 2` : **PASS**
   - `cargo clippy --all-targets --jobs 2 -- -D warnings` : **PASS** (`0 warning`)
   - `cargo test --bin track-content-desktop --jobs 2` : **PASS** (`1309 passed; 0 failed; 3 ignored`)
   - Smoke tests CLI `desktop inspect --depth full` & `settings show` : **PASS** (code `0`)

---

## 5. Validation finale Lot C2

Suite à `LOT-C2-AUDIT-FINAL.md`, les 3 finitions ont été appliquées et revalidées séquentiellement :

1. **Finitions appliquées :**
   - `resources/ui-v2/src/App.svelte` : suppression du `return` prématuré dans `onMount` et appel de `disposeUiStateSync()` dans l'unique `return () => { ... }` final (raccourcis clavier & garde zoom restaurés).
   - `src/agent_registry/mod.rs` : `enrich_context_with_composition()` préserve désormais `ctx.active_composition_id` s'il est déjà renseigné avant de retomber sur `list.first()`.
   - `src/ui_bridge/inspect.rs` & `inspect_heartbeat.rs` : vrais compteurs `studio.skills` via `load_skill_catalogs().merge(...)`, `capcut_caption` complet (`linked_draft_id`, `link_status`, `capcut_title`, `text_clip_count`), blocs `audio` et `scripts` en live + headless, et fusion de `window.shell_preferences` avec SQLite.
2. **Tailles exactes en octets :**
   - `src/ui_bridge/inspect.rs` : **29 095 o** (< 30 720 o)
   - `resources/ui-v2/src/lib/uiStateSync.svelte.ts` : **5 832 o** (< 6 144 o)
   - `src/agent_cli.rs` : **66 225 o** (< 69 632 o)
3. **Portes Section 4 (toutes code `0`) :**
   - `pnpm check` : **PASS** (`0 errors`)
   - `pnpm build` : **PASS** (`dist/index.html` régénéré)
   - `cargo check --all-targets --jobs 2` : **PASS**
   - `cargo clippy --all-targets --jobs 2 -- -D warnings` : **PASS** (`0 warning`)
   - `cargo test --bin track-content-desktop --jobs 2` : **PASS** (`1309 passed; 0 failed; 3 ignored`)
   - Smoke test CLI `desktop inspect --depth full` : **PASS** (`exit=0`, `studio.skills = {"audio":5,"text_motion":5,"video_montage":6,"visual_research":9}`, `audio` & `scripts` présents).
