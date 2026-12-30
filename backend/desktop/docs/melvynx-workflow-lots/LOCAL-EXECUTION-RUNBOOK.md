# Runbook d'Exécution Locale — Lots 1, 2 & 3 (Code déjà livré par l'Architecte Cloud)

> **Rôle de l'agent local :** Tout le code métier des **Lots 1, 2 (A/B/C) et 3 (A/B)** est déjà appliqué sur le disque (`tc_v1.249.0` → `tc_v1.255.0`).
> Ta mission est strictement d'exécuter :
> 1. les **9 micro-raccordements de modules** ci-dessous (1–4 lignes chacun),
> 2. la synchronisation éventuelle du catalogue RPC (`ui-rpc-methods.json`) si un test de parité le demande,
> 3. **UNE SEULE passe complète de compilation, tests et Porte Qualité 6/6**,
> 4. la rédaction du rapport factuel `backend/desktop/docs/melvynx-workflow-lots/LOTS-1-3-EXECUTION-REPORT.md`.

---

## 0. Interdictions strictes (Fichiers protégés)

Ne modifie **JAMAIS** :
- `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`
- `backend/desktop/src/storage/mod.rs`
- `backend/desktop/src/channel_analytics/youtube_oauth.rs`
- `frontend/desktop-ui/src/lib/state.svelte.ts`
- `frontend/desktop-ui/src/lib/studio.svelte.ts`
- `scripts/bridge-watch.ps1`

Interdictions d'hygiène :
- Zéro `#[allow(dead_code)]`, zéro `Command::new(...)`, zéro couleur `#hex` ou `rgba(...)` codée en dur en UI v2, zéro dépendance ajoutée.
- Ne jamais lancer deux commandes `cargo` en parallèle ; toujours utiliser `--jobs 2`.

---

## 1. Micro-raccordement du nouveau module `channel_publish` (9 fichiers, ~20 lignes au total)

1. **`backend/desktop/crates/tc-studio/src/lib.rs`** :
   Ajouter juste après `pub mod channel_plan;` :
   ```rust
   #[path = "../../../src/channel_publish/mod.rs"]
   pub mod channel_publish;
   ```
2. **`backend/desktop/crates/tc-agent-cli/src/lib.rs`** :
   Ajouter `channel_publish,` dans `pub use tc_studio::{ ... };`.
3. **`backend/desktop/src/desktop_main.rs`** :
   Ajouter `channel_publish,` dans `pub use tc_studio::{ ... };`.
4. **`backend/desktop/src/agent_cli/schemas.rs`** :
   Ajouter juste après `schema!("channel-plan-launch-request.v1.schema.json"),` :
   ```rust
   schema!("channel-publish-youtube-request.v1.schema.json"),
   ```
5. **`backend/desktop/src/agent_cli/mod.rs`** :
   - Déclarer `mod channel_publish;` après `mod channel_plan;`.
   - Dans le `match` principal (à côté de `channel-plan`), ajouter :
     ```rust
     [command, rest @ ..] if command == "channel-publish" => channel_publish::dispatch(rest),
     ```
   - Ajouter la ligne d'aide `channel-publish status|oauth-start|oauth-disconnect|youtube-upload|open-studio` dans `print_help()`.
6. **`backend/desktop/src/ui_bridge/mod.rs`** :
   Ajouter `pub mod channel_publish;` après `pub mod channel_plan;`.
7. **`backend/desktop/src/ui_bridge/handlers.rs`** :
   Juste après le bloc `m if m.starts_with("channel_plan.") => { ... }`, ajouter :
   ```rust
   m if m.starts_with("channel_publish.") => {
       super::channel_publish::dispatch(m, &request.params, context, &mut events)
           .unwrap_or_else(|| {
               Err((
                   "unknown_method",
                   format!("Méthode de publication inconnue : {m}"),
               ))
           })
   }
   ```
8. **`backend/desktop/src/agent_registry/mod.rs`** :
   - Ajouter `pub mod catalog_cli_channel_publish;` après `pub mod catalog_cli_channel_plan;`.
   - Dans `registry()`, ajouter `all.extend(catalog_cli_channel_publish::cli_channel_publish_commands());`.
9. **`backend/desktop/src/ui_bridge/parity_contract_tests.rs`** :
   Ajouter dans `expected_paths` les nouveaux modules créés :
   - `"src/niche_forge/golden_examples.rs"`
   - `"schemas/niche-forge-golden-example-request.v1.schema.json"`
   - `"src/channel_publish/mod.rs"`
   - `"src/channel_publish/oauth.rs"`
   - `"src/channel_publish/youtube_upload.rs"`
   - `"src/agent_cli/channel_publish.rs"`
   - `"src/ui_bridge/channel_publish.rs"`
   - `"src/agent_registry/catalog_cli_channel_publish.rs"`
   - `"schemas/channel-publish-youtube-request.v1.schema.json"`

*(Si `crates/tc-agent-cli/src/parity_tests.rs` ou `agent_registry/tests.rs` vérifie un compteur exact de commandes/RPC ou la synchronisation du catalogue RPC, mets à jour uniquement ce compteur/catalogue après vérification réelle et documente-le dans le rapport.)*

---

## 2. Séquence de Validation Unique (Séquentielle, `--jobs 2`)

Exécuter dans l'ordre exact et corriger toute erreur de compilation/lint/test strictement dans le périmètre des Lots 1–3 :

1. `pnpm --dir frontend/desktop-ui check` → **0 error, 0 warning**
2. `pnpm --dir frontend/desktop-ui build` → **code 0**
3. `cargo clippy --manifest-path backend/desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. Tests ciblés Lots 1, 2 & 3 (chacun **0 failed**) :
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 review_batch`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 native_export`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 golden_examples`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 niche_forge`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 active_planner`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 skill_proposals`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 channel_plan`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 channel_publish`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 schemas`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 parity_contract_tests`
   - `cargo test --manifest-path backend/desktop/Cargo.toml --jobs 2 agent_registry -- --test-threads=1`
5. Porte Qualité complète :
   `powershell -ExecutionPolicy Bypass -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (FAIL: 0, WARN: 0)**
6. Build binaire debug :
   `cargo build --manifest-path backend/desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0**

---

## 3. Rapport Final Obligatoire

Écrire `backend/desktop/docs/melvynx-workflow-lots/LOTS-1-3-EXECUTION-REPORT.md` contenant :
- La liste exacte des fichiers modifiés par l'agent local (et toute correction éventuelle),
- La vérification explicite que les 9 fichiers protégés ont 0 diff,
- Les résultats exacts (pass/fail/warnings/durée) de chacune des 6 portes ci-dessus,
- Les tailles en octets de tous les fichiers touchés par les Lots 1, 2 et 3.
