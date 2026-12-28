# Guide de Vérification Locale — Lots Q1 & Q2 (Quotas, Context Window & Relais de Secours)

- **Date :** 2026-12-28
- **Bundle appliqué :** `tc_v1.224.0_lots_q1_and_q2_quotas_context_fallback.zip` (18 fichiers code Rust + UI v2)
- **Objectif de l'agent local :** finaliser les **2 micro-ajouts de contrats** ci-dessous, compiler, lancer tous les tests et la Porte Qualité, corriger toute erreur de compilation / Clippy / `svelte-check` / test cassé, puis rédiger un rapport factuel exhaustif pour l'audit Cloud.

---

## 1. Les 2 Micro-Ajouts de Contrats à Poser (2 fichiers)

### Ajout A — `backend/desktop/schemas/ui-rpc-methods.v1.json`
Ajouter ces **5 nouvelles méthodes `chat.*`** en ordre alphabétique parmi les méthodes `chat.*` existantes (ne rien supprimer d'autre) :
```json
    {"method":"chat.fallback.get","params":[],"gate":null},
    {"method":"chat.fallback.set","params":["allowClaudeOauthProbe","allow_claude_oauth_probe","mode","order"],"gate":null},
    {"method":"chat.threads.fork_summary","params":["threadId","thread_id"],"gate":null},
    {"method":"chat.usage.refresh","params":["threadId","thread_id"],"gate":null},
    {"method":"chat.usage.status","params":["threadId","thread_id"],"gate":null},
```

### Ajout B — `backend/desktop/src/ui_bridge/parity_contract_tests.rs`
1. Dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`, ajouter ces **6 chemins** dans `expected_paths` :
   - `"src/local_chat/usage.rs"`
   - `"ui/src/lib/localChatUsage.ts"`
   - `"ui/src/styles/local-chat-quota.css"`
   - `"ui/src/components/chat/ChatInlineComposer.svelte"`
   - `"ui/src/components/chat/ChatQuotaPopover.svelte"`
   - `"ui/src/components/chat/ChatFallbackBanner.svelte"`
2. Dans `perf3_canvas_timelines_and_video_review_budgets`, ajouter juste après la vérification de `local-chat.css` :
   ```rust
   let quota_css = fs::read_to_string(
       source_path(manifest_dir, "ui/src/styles/local-chat-quota.css"),
   )
   .expect("local-chat-quota.css should be readable");
   assert!(
       !quota_css.contains('#') && !quota_css.contains("rgba("),
       "local-chat-quota.css must use tokens.css variables exclusively"
   );
   ```

---

## 2. Invariants Stricts à Ne Jamais Enfreindre

- **0 octet modifié** sur : `Cargo.toml`, `Cargo.lock`, `backend/desktop/Cargo.toml`, `backend/desktop/Cargo.lock`, `frontend/desktop-ui/package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs`, `scripts/bridge-watch.ps1`, `frontend/desktop-ui/src/components/Titlebar.svelte`, `frontend/desktop-ui/src/components/studio/StudioTimelineStrip.svelte`, `frontend/desktop-ui/src/components/studio/text/TextAudioTimeline.svelte`.
- **0** `#[allow(dead_code)]`, **0** `std::process::Command::new` dans `local_chat/`.
- **0** `#` hex ni `rgba(` dans `local-chat.css` et `local-chat-quota.css`.
- **0 secret / jeton OAuth** recopié dans aucun log ni rapport.
- **0 `git commit`** (laisse l'arbre de travail propre et prêt pour l'audit critique du Cloud).

---

## 3. Portes de Vérification Obligatoires (toutes à exécuter jusqu'à PASS 100 %)

1. **UI v2 :** `pnpm --dir frontend/desktop-ui check && pnpm --dir frontend/desktop-ui build` (`0` erreur `svelte-check`, `dist/` reconstruit).
2. **Rust Clippy strict :** `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` (`0` warning, `0` erreur).
3. **Tests unitaires ciblés puis complets :**
   - `cargo test --manifest-path backend/desktop/Cargo.toml --workspace local_chat`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --workspace parity_contract`
   - `pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1` (**6/6 PASS, FAIL: 0, WARN: 0**).
4. **Sondes CLI réelles sur `backend/desktop/target/debug/track-content-desktop.exe`** (flux redirigés, 0 fenêtre console) :
   - `--compact chat usage` (vérifier exit `0`, JSON valide avec `providers` = 3, `fallbackPolicy.mode == "ask"`, `mediaQuotas.stt` et `mediaQuotas.creative` présents, et `0` secret/jeton) ;
   - `--compact chat fallback show` (exit `0`, `mode == "ask"`) ;
   - Test garde `Conseil` (`TC_CHAT_ACCESS_MODE=readonly`) :
     - `--compact chat usage` -> **exit `0`** (autorisé) ;
     - `--compact chat usage --refresh` -> **exit `2`** (`READONLY_MODE_BLOCKED`) ;
     - `--compact chat fallback set --mode auto` -> **exit `2`** (`READONLY_MODE_BLOCKED`).

---

## 4. Rapport de Vérification Obligatoire (pour l'audit Cloud)

Écris le rapport complet dans :
`backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-VERIFICATION-REPORT.md`

Contenu obligatoire :
1. Liste exacte de tous les fichiers modifiés/créés et leurs tailles en octets.
2. **Chaque bug, erreur de compilation, warning Clippy, erreur `svelte-check` ou ajustement que tu as trouvé et corrigé** (avec `fichier:ligne` exact et justification).
3. Tableau exact des 6 portes de `Invoke-MaintenanceGate.ps1` (`PASS/FAIL`, durées, nombre exact de tests passés).
4. Sorties réelles des 5 sondes CLI de la Section 3 (sans aucun secret).
5. Vérification explicite que **0** fichier protégé n'a été touché et qu'aucun `git commit` n'a été créé.
