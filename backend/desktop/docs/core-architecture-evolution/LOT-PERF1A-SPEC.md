# LOT-PERF1A-SPEC — Retrait Studio/CEF HyperFrames, Garde Mémoire WebView2 & Veille Tech Capability Lab (100 % Code-Only)

**Plan parent :** `native/track-content-desktop/docs/core-architecture-evolution/MASTER-PLAN.md`  
**Ordre :** Lot 1 / 5 (exécuté en **100 % Code-Only**, suivi immédiatement par `LOT-PERF1B-SPEC.md` sans lancer de build/test entre les deux).

---

## 0. RÈGLE ABSOLUE : 100 % CODE-ONLY — ZÉRO COMMANDE LONGUE

- **INTERDICTION STRICTE** d'exécuter `cargo` (`check`, `clippy`, `test`, `build`, `run`), `pnpm` (`check`, `build`), `node --test`, `Capture-PerfBaseline.ps1` ou `Invoke-MaintenanceGate.ps1` pendant ce lot.
- Écris, modifie et supprime **100 % du code** demandé dans cette spécification (Rust, Svelte/TS, schémas JSON, scripts PowerShell ASCII pur, tests unitaires inclus), puis **arrête-toi immédiatement** avec uniquement la liste des fichiers touchés et leurs tailles en octets.
- **Aucune vérification ne sera lancée avant la fin complète de l'écriture de TOUS les lots (`PERF-1A` → `PERF-4`).** La passe globale de build / `clippy` / `pnpm` / tests et corrections progressives est regroupée exclusivement dans `FINAL-VERIFICATION-CHECKLIST.md`.

### Fichiers protégés dans PERF-1A
- `Cargo.toml`, `Cargo.lock`, `browser-runtime/*` *(traités dans `PERF-1B` / `PERF-2`)*
- `src/storage.rs`, `src/editing_studio/voice_studio/*`, `resources/ui-v2/src/components/studio/audio/*`
- `packaging/hyperframes-runtime/*` et les chemins d'export existants *(retirés uniquement en `PERF-4` après absorption native HTML/GSAP)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité
- `src/ui_v2/webview_memory_guard.rs` < 10 Ko ; `src/capability_lab/tech_watch.rs` < 24 Ko ; `HomeCapabilityLabPanel.svelte` < 22 Ko ; `HomeTechWatchTab.svelte` < 14 Ko ; `capabilityLab.svelte.ts` < 18 Ko.
- 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` brut, 100 % `tokens.css`.

---

## Étape 1 — Suppression de la surface/serveur/CEF `HyperframesStudio`

### 1.1 Supprimer 5 fichiers
1. `native/track-content-desktop/src/hyperframes_studio.rs`
2. `native/track-content-desktop/src/hyperframes_studio/startup.rs`
3. `native/track-content-desktop/src/ui_bridge/hyperframes.rs`
4. `native/track-content-desktop/resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/lib/hyperframes.svelte.ts`

### 1.2 Nettoyage Rust (10 fichiers)
1. `src/desktop_main.rs` : retirer `mod hyperframes_studio;`.
2. `src/webview_host.rs` : retirer `Surface::HyperframesStudio` de `enum Surface` ; mettre à jour le commentaire et le test `activating_an_unprepared_cef_surface_preserves_the_current_surface` (`Surface::CanvasRenderer`).
3. `src/ui_v2/mod.rs` :
   - Retirer `hyperframes_workspace`, `hyperframes_state`, `last_hyperframes_snapshot_at`, `hyperframes_slot` de `UiV2HostApp`.
   - Retirer `&& active_screen != "hyperframes_studio"` de `browser_screen_allows_mode`.
   - Retirer le paramètre `hyperframes_visible` de `compute_host_repaint_ms` et adapter ses 2 tests.
   - Dans `shutdown_surfaces` et `tick`, retirer tout bloc HyperFrames (`had_hyperframes_commands`, `hf_slot_hwnd`, `evaluate_surface("hyperframes_studio", ...)`, branche `CefCompositorTarget` HyperFrames).
   - Dans `tests`, retirer `"hyperframes_studio"` de `browser_viewport_mode_is_strictly_scoped_across_all_screens` et `"hyperframes.reload"` / `"hyperframes.state"` de `bridge_commands_trigger_host_wakeup_immediately` (compteur `5` → `4`).
4. `src/ui_v2/cef_idle_reaper.rs` : basculer les 2 tests unitaires de `"hyperframes_studio"` vers `"sites"` / `"canvas_renderer"`.
5. `src/ui_v2/agent_live.rs` & `agent_live_tests.rs` : retirer le paramètre `hyperframes` et les alias `"hyperframes-studio" | "hyperframes_studio"`.
6. `src/ui_bridge/mod.rs` & `handlers.rs` : retirer `pub mod hyperframes;`, `hyperframes_state`, `hyperframes_state()` et la route `hyperframes.*`.
7. `src/ui_bridge/inspect.rs`, `inspect_heartbeat.rs` & `inspect_tests.rs` : retirer le paramètre `hyperframes` et conserver `"hyperframes": serde_json::json!({ "removed": true, "mode": "native_option_a" })`.
8. `src/browser_cdp.rs` : retirer `"hyperframes_studio"` de `catalog()` et `status()`.
9. `src/sites/media_helpers.rs` : nettoyer la branche `if surface == "hyperframes_studio"`.
10. `src/ui_bridge/parity_contract_tests.rs` & `src/agent_registry/tests.rs` : retirer `hyperframes_studio` et enregistrer les nouveaux fichiers `src/ui_v2/webview_memory_guard.rs`, `src/capability_lab/tech_watch.rs` et `resources/ui-v2/src/components/screens/home/HomeTechWatchTab.svelte`.

### 1.3 Nettoyage UI v2 (12 fichiers)
Retirer `'hyperframes_studio'` et les types `Hyperframes*` dans :
`types.ts`, `state.svelte.ts` (uniquement `&& screen !== 'hyperframes_studio'` ligne 499), `catalog.ts`, `activityBar.ts`, `App.svelte`, `ActivityBar.svelte`, `Sidebar.svelte`, `PopoverHost.svelte`, `WorkPanel.svelte`, `CommandPaletteModal.svelte`, `NavigatorWorkspace.svelte`, `SettingsAgentHealthCard.svelte`.

---

## Étape 2 — Garde Mémoire WebView2 au Repos (`src/ui_v2/webview_memory_guard.rs`)

1. Créer `src/ui_v2/webview_memory_guard.rs` (< 10 Ko) :
   - `DEFAULT_WEBVIEW_IDLE_LOW_MEM_SECS = 30`, env `TRACK_CONTENT_WEBVIEW_IDLE_SUSPEND_SEC` (`0` = désactivé, sinon `10..=3600`).
   - `WebViewMemoryAction { None, SetNormalAndResume, SetLowMemory, SetLowMemoryAndSuspend }`.
   - `WebViewMemoryGuard::evaluate(&mut self, now, focused, exposed, busy)` (`O(1)`, sans ré-émission redondante, jamais actif si `focused || busy`).
   - `#[cfg(windows)] pub fn apply_webview2_memory_action(webview: &wry::WebView, action: WebViewMemoryAction)` : vérifie les interfaces COM disponibles dans `webview2-com` déjà présent dans `Cargo.lock` (`ICoreWebView2_19::SetMemoryUsageTargetLevel` si dispo + `ICoreWebView2_3::TrySuspend`/`Resume`), avec repli silencieux propre si le runtime Edge local est plus ancien.
   - Brancher dans `UiV2HostApp::tick` (`src/ui_v2/mod.rs`) avec `busy = audio_playing || self.agent_live.needs_fast_tick() || browser_surface_active`.
   - 4 tests unitaires hors-ligne : timeout avant abaissement, suspension minimisée + reprise au focus, blocage quand busy, désactivation si timeout `None`.

---

## Étape 3 — Boîte « Veille Tech & Nouveautés Dev » dans Capability Lab

1. **Table SQLite autonome (`src/capability_lab/store.rs`, 0 octet dans `src/storage.rs`) :**
   - `capability_tech_watch(watch_id, source_repo, release_tag, title, published_at, release_url, summary, highlights_json, status, promoted_gap_id, created_at_ms, updated_at_ms, UNIQUE(source_repo, release_tag))` + index `(status, updated_at_ms DESC)`.
2. **Module `src/capability_lab/tech_watch.rs` (< 24 Ko) & DTOs (`src/capability_lab/mod.rs`) :**
   - 4 dépôts par défaut : `heygen-com/hyperframes`, `greensock/GSAP`, `mrdoob/three.js`, `FFmpeg/FFmpeg`.
   - `TECH_WATCH_STATUSES`: `"new" | "promoted" | "archived" | "ignored"`.
   - `parse_github_release_json` (pur hors-ligne, extrait tag/titre/date/url/résumé <= 500 car. + <= 5 highlights).
   - `upsert_discovered_release` : anti-doublon strict — ne jamais écraser ni réveiller une release déjà en base (`ignored` / `archived` / `promoted`).
   - `check_tech_watch` via `reqwest::blocking::Client` (GitHub Releases API `/releases/latest`, timeout 10 s, erreurs réseau isolées dans `report.errors`).
   - `update_tech_watch_status` + `promote_tech_watch_to_gap` (crée un `SoftwareGapRecord` pré-rempli avec brief d'intégration + marque `promoted` + idempotence `already_promoted`).
   - Ajouter `new_tech_watch_count: usize` dans `CapabilityLabSummary`.
   - 4 tests unitaires hors-ligne dans `src/capability_lab/tests.rs`.
3. **Parité Agent-First :**
   - Schéma `schemas/capability-tech-watch-status.v1.schema.json` enregistré dans `src/agent_cli/schemas.rs`.
   - 4 CLI (`src/agent_cli/benchmark.rs`) : `benchmark tech-watch list|check|status|promote`.
   - 4 RPC (`src/ui_bridge/capability_lab.rs`) : `capability_lab.tech_watch.{list,check,update_status,promote}`.
   - 4 entrées SSOT (`src/agent_registry/catalog_cli_capability_lab.rs`) avec mapping 1:1 (0 exception `ALLOWED_UNMAPPED_RPCS`).
4. **UI v2 (`capabilityLab.svelte.ts`, `HomeCapabilityLabPanel.svelte`, `HomeTechWatchTab.svelte`) :**
   - 2 sous-onglets dans `HomeCapabilityLabPanel.svelte` : **`Benchmarks & Manques`** | **`Veille Tech`** (pastille `newTechWatchCount` si > 0).
   - `HomeTechWatchTab.svelte` (< 14 Ko, 100 % `tokens.css`) : filtres statut, bouton **`Vérifier les nouveautés`**, et 3 actions par fiche : **`Intégrer via agent`** (promeut en `software_gap` + copie le prompt technique dans le presse-papiers), **`Archiver`**, **`Ignorer`**.
