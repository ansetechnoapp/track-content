# Guide de Revue, Câblage et Validation Locale — Lots C1 → C2b

Ce guide accompagne le code livré par l'Architecte Cloud dans `tc_v1.200.0_multiplatform_cockpit_lots_c1_to_c2b.zip`.

## 1. Inventaire du code Cloud déjà déposé sur disque
| Lot | Fichier | État à l'arrivée | Action agent local |
| :--- | :--- | :--- | :--- |
| **C1** | `browser-runtime/src/keyboard_relay.rs` | Module complet + tests | Déclarer dans `lib.rs`, câbler `host.rs` + `protocol.rs` v12 + `session_contexts.rs` + `native_viewport.rs` + `host_cef_slot.rs` + `ui_v2/mod.rs` + `App.svelte` + `WorkPanel.svelte` + `workspace_hub` + `channel_plan` |
| **C2a** | `src/channel_analytics/{mod,store,youtube_oauth,youtube_api,tests}.rs` | Modules complets + tests | Déclarer `pub mod channel_analytics;` dans `desktop_main.rs`, câbler `ui_bridge/analytics.rs`, OAuth `connections_hub`, `channel_plan` (`published_external_id`, `default_style_variation_id`) |
| **C2a** | `resources/ui-v2/src/components/studio/timeline/timelineRetentionOverlay.ts` | Module TS complet (`pnpm check` OK) | Câbler dans `TimelineCanvasSurface.svelte`, `timelineCanvasRenderer.ts` et `UnifiedTimelineToolbar.svelte` |
| **C2a** | `src/agent_cli/analytics.rs` + `src/agent_registry/catalog_cli_analytics.rs` + 3 schémas v1 | Modules complets | Brancher 1 ligne dans `agent_cli/mod.rs`, `agent_registry/mod.rs`, `agent_cli/schemas.rs`, brancher `ch.platform`/`ch.cef_session_id` et composition réelle dans `cmd_post_mortem` |
| **C3** | `src/sites/flow_browser/human_verification.rs` | **Déjà câblé & compilé** | Vérifier tests + message UI |
| **C3** | `src/channel_analytics/{tiktok_csv,probes}.rs` | Modules complets + tests | Brancher isolation CDP `(page_id, session_id)` + `--session` dans `browser_agent_cli.rs`, bloquer `switch_mode(true)` en mode manuel dans `media_helpers.rs`, relier `analytics probe` aux états live |
| **C2b** | `src/channel_analytics/youtube_reporting.rs` + `src/creators_radar/tiktok_oembed.rs` | Modules complets + tests | Déclarer `tiktok_oembed` dans `creators_radar/mod.rs`, brancher `reporting-sync` et `creators.pin_tiktok_url` + UI épingle 1-clic |

## 2. Ordre d'exécution recommandé pour l'agent local
1. **Revue critique des fichiers livrés :** vérifier imports, types exacts, visibilités (`pub`/`pub(crate)`), garde-fous de taille (`0` Rust `> 200 Ko`, `0` UI v2 `> 45 Ko`), `0 #[allow(dead_code)]`, `0 Command::new` brut, `100 % tokens.css`. Corriger immédiatement toute friction.
2. **Câblage séquentiel `C1 -> C2a -> C3 -> C2b`** en suivant strictement `LOT-C1-SPEC.md`, `LOT-C2A-SPEC.md`, `LOT-C3-SPEC.md` et `LOT-C2B-SPEC.md`.
3. **Recompilation unique du runtime CEF v12 :**
   - `node native/track-content-desktop/browser-runtime/build.mjs`
   - `cargo test --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml`
   - `cargo clippy --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml --all-targets -- -D warnings`
4. **Passe finale de validation (une seule fois après tout le câblage) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build`
   - `native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` (**6/6 PASS, FAIL: 0, WARN: 0**)
   - Smoke tests CLI `--compact`: `analytics pulse`, `agent schema analytics-pulse-response.v1`, `agent search "analytics retention tiktok"`
5. **Rapport obligatoire pour l'audit complet du Cloud :**
   - Écrire `native/track-content-desktop/docs/multiplatform-cockpit-evolution/ALL-C-LOTS-LOCAL-REPORT.md` avec : liste exhaustive des fichiers créés/modifiés + tailles exactes en octets, corrections apportées au code Cloud, sorties réelles des portes (CEF v12, `pnpm`, `Invoke-MaintenanceGate.ps1`, smoke tests CLI) et tout point de vigilance résiduel.
