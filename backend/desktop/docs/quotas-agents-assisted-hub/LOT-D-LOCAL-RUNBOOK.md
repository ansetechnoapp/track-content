# Runbook Local — Clôture Lots A → B → C → D (Quotas « Niveau Terminal », Cerveau Agents & File Prompts Assistés)

- **Date :** 2026-12-29
- **Statut livraison Cloud (Code-Only, `skipBuild: true`) :**
  - **Lot A** (`tc_v1.240.0_lot_a_quotas_terminal_code_only.zip`) — **APPLIQUÉ** (12 fichiers Rust + Svelte 5 + CSS).
  - **Lot B** (`tc_v1.241.0_lot_b_agents_ai_pool_code_only.zip`) — **APPLIQUÉ** (12 fichiers Rust + JSON + Skill + patches HTTP + ticket `software_gap` Agnes AI).
  - **Lot C** (`tc_v1.242.0_lot_c_d_assisted_hub_and_runbook_code_only.zip`) — **APPLIQUÉ** (19 fichiers : moteur `assisted_generation/{mod,contract,store,inbox}.rs`, CLI `agent_cli/assisted.rs`, RPC `ui_bridge/assisted.rs`, registre `catalog_cli_assisted.rs`, schéma JSON v1, `crates/{tc-studio,tc-agent-cli}/src/lib.rs`, `local_chat/guard.rs`, `workspace_leases/guard.rs`, `provider_provenance.rs`, UI v2 `assistedGeneration.svelte.ts`, `AssistedGenerationQueuePanel.svelte`, `assisted-queue.css`, 5ᵉ onglet `GovernanceScreen.svelte`, push `shellPushHandlers.ts`, pilule `NavigatorActions.svelte`, patches `agent-control`).

---

## Phase 1 — Raccordements chirurgicaux (0 commande lourde avant la fin)

Avant de lancer la passe de vérification groupée, appliquer ces **8 micro-raccordements** exacts (fichiers non écrasés par le Cloud afin de préserver 100 % de leurs lignes) :

1. **`backend/desktop/src/desktop_main.rs`** : ajouter `assisted_generation,` dans `pub use tc_studio::{ ... };`.
2. **`backend/desktop/src/ui_bridge/mod.rs`** :
   - ajouter `pub mod assisted;` (ordre alphabétique) ;
   - à côté de `spawn_vision_inbox_watcher(Arc::clone(&hub), Arc::clone(&shutdown));`, lancer `spawn_assisted_inbox_watcher(Arc::clone(&hub), Arc::clone(&shutdown));` (boucle 25 s identique, appelant `crate::assisted_generation::inbox::poll_assisted_inbox_once(&mut store, &mut tracker, None, None, true)` uniquement quand `store.has_pending_jobs()`, et diffusant `assisted::inbox_events(&report)` sur `hub`).
3. **`backend/desktop/src/ui_bridge/handlers.rs`** : dans `dispatch(...)`, juste à côté de `m if m.starts_with("vision.")`, ajouter :
   ```rust
   m if m.starts_with("assisted.") => {
       super::assisted::dispatch(m, &request.params, context, &mut events)
           .unwrap_or_else(|| Err(("unknown_method", format!("Méthode assisted inconnue : {m}"))))
   }
   ```
4. **`backend/desktop/src/agent_cli/mod.rs`** :
   - ajouter `mod assisted;` ;
   - dans `dispatch(...)` à côté de `vision`, ajouter `[command, rest @ ..] if command == "assisted" => assisted::dispatch(rest),`.
5. **`backend/desktop/src/agent_registry/mod.rs`** :
   - ajouter `pub mod catalog_cli_assisted;` ;
   - dans `registry()`, ajouter `all.extend(catalog_cli_assisted::cli_assisted_commands());`.
6. **`backend/desktop/src/agent_cli/schemas.rs`** : ajouter `schema!("assisted-job-create-request.v1.schema.json"),` dans `SCHEMAS`.
7. **`backend/desktop/src/sites/flow_browser/native_downloads.rs`** : dans `Event::DownloadStarted`, après avoir calculé `let clean_page = media_import::clean_url(&page_url);`, consulter `super::provider_provenance::match_armed_assisted_project((page_id > 0).then_some(page_id), &clean_page)`. Si `Some((_job_id, armed_pid))` est retourné, résoudre son `Project` via `media_import::project_context(&armed_pid).ok().and_then(|c| c.import_project)` pour router le téléchargement CEF directement vers le projet du job armé (sans jamais polluer le projet actif si différent).
8. **Recopie des 4 patches hors préfixes watcher + parité RPC** :
   - Copier `backend/desktop/docs/quotas-agents-assisted-hub/tools-patches/media-archive-search.mjs` → `tools/media-archive-search.mjs`
   - Copier `backend/desktop/docs/quotas-agents-assisted-hub/tools-patches/openverse-image-search.mjs` → `tools/openverse-image-search.mjs`
   - Copier `backend/desktop/docs/quotas-agents-assisted-hub/agent-control-patches/web-proof-capture.mjs` → `backend/desktop/agent-control/web-proof-capture.mjs`
   - Copier `backend/desktop/docs/quotas-agents-assisted-hub/agent-control-patches/agent-control.mjs` → `backend/desktop/agent-control.mjs`
   - Mettre à jour `backend/desktop/schemas/ui-rpc-methods.v1.json` si nécessaire pour enregistrer `assisted.*` (`list`, `show`, `enqueue`, `arm`, `disarm`, `copy_batch`, `deliver`, `pick_deliver`, `cancel`, `poll_inbox`) et `chat.usage.*` / `chat.fallback.*` afin que `parity_contract_tests` soit 100 % vert.

---

## Phase 2 — Passe Unique de Vérification, Corrections Progressives & Validation Finale (Lot D)

Exécuter séquentiellement (Track Content Desktop fermé pour éviter tout verrou `.exe`) et corriger progressivement toute erreur/warning remontée jusqu'au vert complet :

1. **Invariants protégés :** vérifier que `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs` et `scripts/bridge-watch.ps1` ont **0 octet modifié**, 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` brut, 0 couleur hex/rgba hors `tokens.css`.
2. **UI v2 :** `pnpm --dir frontend/desktop-ui check` (**0 erreur**) puis `pnpm --dir frontend/desktop-ui build` (`dist/` synchronisé, chunk d'entrée `< 205 Ko`).
3. **Rust Clippy :** `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` (**0 warning, 0 erreur**).
4. **Tests Rust :** `cargo test --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests` — vérifier en particulier :
   - `local_chat::tests` (bug `]0, 1] -> x100` corrigé, `agy 1.6.5` `snake_case`, `retain_unexpired_window`, `aiVideo` dans `collect_media_quotas_snapshot`),
   - `agent_registry::resolve::tests` (champ `scripts`, `<= 4 096 o`),
   - `editing_studio::ai_video_pool::tests` (`upsampler` exclu de la génération primaire, repli `taaft` `background_batch`, blacklist `vidou`),
   - `assisted_generation::tests` (`NO_RESEARCH_DELEGATION`, `NON_COMMERCIAL_PROVIDER_BLOCKED`, FIFO `(page_id, allowed_hosts)`, double passe `_assisted_inbox/`),
   - `ui_bridge::parity_contract_tests`.
5. **Porte de Maintenance Unifiée :** exécuter `backend/desktop/packaging/Invoke-MaintenanceGate.ps1` (**6/6 PASS, FAIL: 0, WARN: 0**).
6. **Build binaire debug + Synchronisation Skills + Smoke tests CLI réels :**
   - `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop`
   - `track-content-desktop --compact editing-studio skills sync-agent-standard` (propage `web_media_research_router.md` enrichi des 9 Tops dans `.agents/skills/`).
   - Smoke tests hors-ligne :
     - `track-content-desktop --compact chat status` (vérifier détection `agy.exe 1.6.5` & `codex.exe 0.180.0`),
     - `track-content-desktop --compact chat usage` (vérifier `aiVideo` + 0 blocage),
     - `track-content-desktop --compact agent resolve --task "chercher images libres wikimedia sans navigateur"` (vérifier `<= 4 Ko` + `scripts` non vide),
     - `track-content-desktop --compact editing-studio ai-video pool-status`,
     - `track-content-desktop --compact assisted list`,
     - test négatif `assisted enqueue` sur `providerId: "pexels"` -> doit retourner `NO_RESEARCH_DELEGATION`.
   - Enregistrer le ticket `software_gap` Agnes AI dans Capability Lab depuis `backend/desktop/docs/quotas-agents-assisted-hub/agnes-software-gap.v1.json` si souhaité (ou conserver le fichier JSON prêt).
7. **Rapport de clôture :** rédiger `backend/desktop/docs/quotas-agents-assisted-hub/LOTS-A-TO-D-FINAL-REPORT.md` (résultats exacts de chaque porte, tailles fichiers, sorties smoke tests, statut `VERDICT: CLOS_VERTE`) sans faire de `git commit` avant contre-audit Cloud.
