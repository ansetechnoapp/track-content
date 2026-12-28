# Rapport de Vérification Locale — Lots Q1 & Q2 (Quotas, Context Window & Relais de Secours)

- **Date :** 2026-12-28 23:54 CET
- **Base Git :** `2a749bf0 feat(frontend): add agent activity and control handler modules` (**0 commit créé**)
- **Référentiel :** `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-VERIFICATION-GUIDE.md`
- **Verdict global :** **100 % PASS** — `pnpm check && pnpm build` PASS, `cargo clippy --workspace --bins --tests -- -D warnings` PASS (0 warning), tests unitaires `local_chat` (7/7) et `parity_contract` (5/5) PASS, `Invoke-MaintenanceGate.ps1` **6/6 PASS (FAIL: 0, WARN: 0)**, et **5/5 sondes CLI réelles PASS** (0 secret/jeton recopié).

---

## 1. Liste exacte des fichiers modifiés / créés et tailles en octets

### Fichiers source, schémas, contrats et docs (hors assets hashés `dist/`)

| Statut Git | Chemin | Taille (octets) |
| :---: | :--- | ---: |
| `M` | `backend/desktop/docs/maintenance-gate-report.md` *(généré par la Porte)* | 2 552 |
| `M` | `backend/desktop/schemas/ui-rpc-methods.v1.json` *(Ajout A : 5 méthodes `chat.*`)* | 59 083 |
| `M` | `backend/desktop/src/agent_cli/chat.rs` | 5 207 |
| `M` | `backend/desktop/src/agent_registry/catalog_cli_chat.rs` | 4 750 |
| `M` | `backend/desktop/src/editing_studio/cloud_stt/quota.rs` | 16 558 |
| `M` | `backend/desktop/src/local_chat/guard.rs` *(corrigé Clippy)* | 9 282 |
| `M` | `backend/desktop/src/local_chat/mod.rs` | 15 372 |
| `M` | `backend/desktop/src/local_chat/providers.rs` | 26 129 |
| `M` | `backend/desktop/src/local_chat/runner.rs` *(corrigé Clippy)* | 48 334 |
| `M` | `backend/desktop/src/local_chat/store.rs` | 38 390 |
| `M` | `backend/desktop/src/ui_bridge/local_chat.rs` | 9 923 |
| `M` | `backend/desktop/src/ui_bridge/parity_contract_tests.rs` *(Ajout B : 6 chemins + assertion CSS)* | 38 140 |
| `M` | `backend/desktop/src/workspace_leases/guard.rs` | 8 737 |
| `M` | `frontend/desktop-ui/src/components/chat/ChatModelPicker.svelte` | 10 351 |
| `M` | `frontend/desktop-ui/src/components/chat/WorkPanelChatView.svelte` | 20 396 |
| `M` | `frontend/desktop-ui/src/components/screens/settings/LocalAgentSubscriptionsCard.svelte` | 8 048 |
| `M` | `frontend/desktop-ui/src/lib/localChat.svelte.ts` | 29 193 |
| `??` | `backend/desktop/src/local_chat/usage.rs` | 36 905 |
| `??` | `frontend/desktop-ui/src/components/chat/ChatFallbackBanner.svelte` | 2 032 |
| `??` | `frontend/desktop-ui/src/components/chat/ChatQuotaPopover.svelte` | 11 672 |
| `??` | `frontend/desktop-ui/src/lib/localChatUsage.ts` | 6 702 |
| `??` | `frontend/desktop-ui/src/styles/local-chat-quota.css` | 7 258 |
| `??` | `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-CLOUD-BRIEF.md` | 18 578 |
| `??` | `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-LOCAL-OPINION.md` | 17 300 |
| `??` | `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-VERIFICATION-GUIDE.md` | 5 191 |

- **Build UI v2 :** `frontend/desktop-ui/dist/` reconstruit (**143 assets**, `entry: 88,5 KB`, `largest: 181,9 KB`, `total: 3027,5 KB`), `motion-runtimes/tc-scene-engine.js` = `96 510 o`.
- **Fichier créé pour ce rapport :** `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-VERIFICATION-REPORT.md`.

### Détail des 2 micro-ajouts de contrats appliqués (Section 1)

- **Ajout A — `backend/desktop/schemas/ui-rpc-methods.v1.json` (lignes 127–141) :** insertion alphabétique exacte des 5 méthodes `chat.fallback.get`, `chat.fallback.set`, `chat.threads.fork_summary`, `chat.usage.refresh`, `chat.usage.status` (`+5/-0` lignes). Aucune méthode existante supprimée.
- **Ajout B — `backend/desktop/src/ui_bridge/parity_contract_tests.rs` :**
  - ajout des 6 chemins (`src/local_chat/usage.rs`, `ui/src/lib/localChatUsage.ts`, `ui/src/styles/local-chat-quota.css`, `ui/src/components/chat/ChatInlineComposer.svelte`, `ui/src/components/chat/ChatQuotaPopover.svelte`, `ui/src/components/chat/ChatFallbackBanner.svelte`) dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present` ;
  - ajout de l'assertion anti-`#` / anti-`rgba(` sur `local-chat-quota.css` dans `perf3_canvas_timelines_and_video_review_budgets`.

---

## 2. Bugs, erreurs de compilation, warnings Clippy, `svelte-check` et ajustements corrigés

| Outil | Fichier:ligne | Problème constaté | Correction appliquée |
| :--- | :--- | :--- | :--- |
| `svelte-check` | Tous les fichiers `chat/`, `localChat*`, `LocalAgentSubscriptionsCard.svelte` | **0 erreur, 0 warning** *(3 warnings préexistants hors périmètre : `GovernanceDecisionInbox.svelte:291`, `FrameDesignCanvas...`, `CreatorsRadarManageDrawer...`)* | Aucune modification nécessaire. |
| `cargo clippy -D warnings` (`tc-studio`) | `backend/desktop/src/local_chat/guard.rs:170` | `clippy::manual_contains` : `!rest.iter().any(\|a\| *a == "--refresh")` | Remplacé par `!rest.contains(&"--refresh")`. |
| `cargo clippy -D warnings` (`tc-studio`) | `backend/desktop/src/local_chat/runner.rs:1051` *(et retours `1087`, `1105`, `1118`, `1129`, `1320`, `1329`, `1360`, `1368`)* | `clippy::result_large_err` : variant `Err(TurnFailure)` ≥ `432` octets dans `execute_provider_turn` | Signature changée en `Result<TurnSuccess, Box<TurnFailure>>` et les 8 retours `TurnFailure` encapsulés dans `Box::new(TurnFailure { ... })`. Zéro `#[allow(...)]` ajouté. |
| `cargo test` (`local_chat` & `parity_contract`) | — | **0 échec** au 1er passage après les 2 fixes Clippy (`7/7` + `1/1` + `4/4` PASS). | Aucune. |

### Observations factuelles non bloquantes pour l'audit Cloud

1. **Taille de `runner.rs` :** `48 334 o` (respecte la porte `Rust > 200 KB: 0`, mais dépasse la cible informelle `43 Ko` de l'avis initial).
2. **Latence observée sur `chat usage` :** les sondes 1 à 3 exécutées séquentiellement ont totalisé ~26 s (`updatedAtMs` entre sonde 1 et sonde 3 : `1798498445717 - 1798498436713 = 9 004 ms`), liée au scan des JSONL récents de `~/.claude/projects/` (5 456 tours sur 7 j). Un cache court (TTL 15–30 s) ou scan borné pourrait accélérer encore l'ouverture du popover en suivi ultérieur.
3. **Comptage `codex_cli` et `antigravity_cli` :** conformément à l'avis terrain, les deux remontent honnêtement `"provenance": "unavailable"` / `"Non exposé"` (et `antigravity_cli` précise `"Quota serveur non exposé par agy 1.5.2 (suivi local)"`), sans faux `0 %` serveur.

---

## 3. Portes de vérification (`Invoke-MaintenanceGate.ps1` + tests ciblés)

### Tests unitaires ciblés exécutés avant la Porte Qualité

- `pnpm --dir frontend/desktop-ui check && pnpm --dir frontend/desktop-ui build` : **PASS** (`0` erreur `svelte-check`, `3` warnings préexistants hors `chat/`, `dist/` construit en `40,42 s`, durée totale `1 min 57 s`).
- `cargo clippy --manifest-path backend/desktop/Cargo.toml --workspace --bins --tests -- -D warnings` : **PASS** (0 warning, 0 erreur, `3 min 47 s`).
- `cargo test --manifest-path backend/desktop/Cargo.toml --workspace local_chat` : **PASS** — **7/7** dans `tc-studio` (`0,52 s`).
- `cargo test --manifest-path backend/desktop/Cargo.toml --workspace parity_contract` : **PASS** — **1/1** dans `tc-agent-cli` (`0,44 s`) + **4/4** dans `track-content-desktop` (`0,06 s`).

### Résultat exact de `pwsh -NoProfile -File backend/desktop/packaging/Invoke-MaintenanceGate.ps1`

- **Date :** `2026-12-28 23:53:21` · **Durée totale :** `658,1s` · **Cargo jobs :** `8` (8/8 cœurs logiques)
- **Statut global :** **PASS (FAIL: 0, WARN: 0)**

| Porte | Statut | Durée | Résumé exact |
| :--- | :---: | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | `3,5s` | No residual artifacts or non-ASCII .ps1 issues. |
| 2. Modularity Budget | **PASS** | `0,4s` | Rust >200KB: 0 \| Rust 100-200KB: 17 \| UI v2 >45KB: 0 |
| 3. Cargo Check | **PASS** | `0,0s` | 0 compile errors (--workspace --bins --tests), proven by the clippy pass. |
| 4. Cargo Clippy (-D warnings) | **PASS** | `3,8s` | 0 Clippy warnings/errors (--workspace --bins --tests). |
| 5. Cargo Test | **PASS** | `538,5s` | `tc-agent-cli`: **311 passed; 0 failed; 0 ignored** (45.47s) · `tc-core`: **133 passed; 0 failed; 1 ignored** (37.30s) · `tc-studio`: **1316 passed; 0 failed; 0 ignored** (247.90s) · `track-content-desktop` #1: **459 passed; 0 failed; 2 ignored** (45.29s) · `track-content-desktop` #2: **459 passed; 0 failed; 2 ignored** (45.27s) · `no_unprotected_commands`: **7 passed; 0 failed; 0 ignored** (25.56s). *(Total : 2 685 PASS, 0 FAIL, 5 ignored)* |
| 6. UI v2 (pnpm check & build) | **PASS** | `111,7s` | 0 svelte-check errors, dist built (entry: 88,5 KB (limit 205 KB), largest: 181,9 KB, total: 3027,5 KB, 143 assets). |

---

## 4. Sorties réelles des 5 sondes CLI (`backend/desktop/target/debug/track-content-desktop.exe`)

- **Binaire vérifié :** `backend/desktop/target/debug/track-content-desktop.exe` (`94 270 464 o`, compilé à `2026-12-28 23:41:45`, postérieur à la dernière édition `runner.rs` `23:31:17`).
- **Contrôle secrets sur l'ensemble des 5 sorties :** **`0` correspondance** (aucun jeton OAuth, JWT ni clé API détecté).

### Sonde 1 — `--compact chat usage` (`EXIT=0`)
```json
{"fallbackPolicy":{"allowClaudeOauthProbe":false,"mode":"ask","order":["claude_code","codex_cli","antigravity_cli"]},"mediaQuotas":{"creative":[{"id":"cf_flux","label":"Cloudflare Flux","summary":"0/7000 Neurons/j","usedPercent":0.0},{"id":"poof","label":"Poof Détourage","summary":"0/100 / mois","usedPercent":0.0},{"id":"cloudinary","label":"Cloudinary (30 j)","summary":"0/25000 tx","usedPercent":0.0},{"id":"imagekit","label":"ImageKit (mois)","summary":"0/650 unités","usedPercent":0.0}],"stt":{"providers":[{"id":"gemini_stt","inCooldown":false,"label":"Gemini STT","summary":"0/300 req/j","usedPercent":0.0},{"id":"groq_stt","inCooldown":false,"label":"Groq Whisper","summary":"0/100 req · 0/120 min","usedPercent":0.0},{"id":"cloudflare_stt","inCooldown":false,"label":"Cloudflare STT","summary":"0/9500 Neurons","usedPercent":0.0}],"utcDay":"2026-12-28"}},"ok":true,"providers":[{"accountSlot":"default","cooldownUntilMs":null,"label":"Claude Code","local5hTokens":19646,"local5hTurns":2,"local7dTokens":191750951,"local7dTurns":5456,"note":"Comptage local 5 h / 7 j (~/.claude/projects + Chat)","primary":null,"provenance":"local_estimated","provenanceLabel":"Estimé local","providerId":"claude_code","ready":true,"secondary":null,"updatedAtMs":1798498436713},{"accountSlot":"default","cooldownUntilMs":null,"label":"Codex CLI","local5hTokens":0,"local5hTurns":0,"local7dTokens":0,"local7dTurns":0,"note":null,"primary":null,"provenance":"unavailable","provenanceLabel":"Non exposé","providerId":"codex_cli","ready":true,"secondary":null,"updatedAtMs":1798498436713},{"accountSlot":"default","cooldownUntilMs":null,"label":"Antigravity (agy)","local5hTokens":0,"local5hTurns":0,"local7dTokens":0,"local7dTurns":0,"note":"Quota serveur non exposé par agy 1.5.2 (suivi local)","primary":null,"provenance":"unavailable","provenanceLabel":"Non exposé","providerId":"antigravity_cli","ready":true,"secondary":null,"updatedAtMs":1798498436713}],"threadContext":null,"updatedAtMs":1798498436713}
```
Vérifications : `providers` = **3**, `fallbackPolicy.mode == "ask"`, `mediaQuotas.stt` (3 entrées) et `mediaQuotas.creative` (4 entrées) présents, `0` secret.

### Sonde 2 — `--compact chat fallback show` (`EXIT=0`)
```json
{"ok":true,"policy":{"allowClaudeOauthProbe":false,"mode":"ask","order":["claude_code","codex_cli","antigravity_cli"]}}
```

### Sonde 3 — `TC_CHAT_ACCESS_MODE=readonly --compact chat usage` (`EXIT=0`, autorisé en `Conseil`)
```json
{"fallbackPolicy":{"allowClaudeOauthProbe":false,"mode":"ask","order":["claude_code","codex_cli","antigravity_cli"]},"mediaQuotas":{"creative":[{"id":"cf_flux","label":"Cloudflare Flux","summary":"0/7000 Neurons/j","usedPercent":0.0},{"id":"poof","label":"Poof Détourage","summary":"0/100 / mois","usedPercent":0.0},{"id":"cloudinary","label":"Cloudinary (30 j)","summary":"0/25000 tx","usedPercent":0.0},{"id":"imagekit","label":"ImageKit (mois)","summary":"0/650 unités","usedPercent":0.0}],"stt":{"providers":[{"id":"gemini_stt","inCooldown":false,"label":"Gemini STT","summary":"0/300 req/j","usedPercent":0.0},{"id":"groq_stt","inCooldown":false,"label":"Groq Whisper","summary":"0/100 req · 0/120 min","usedPercent":0.0},{"id":"cloudflare_stt","inCooldown":false,"label":"Cloudflare STT","summary":"0/9500 Neurons","usedPercent":0.0}],"utcDay":"2026-12-28"}},"ok":true,"providers":[{"accountSlot":"default","cooldownUntilMs":null,"label":"Claude Code","local5hTokens":19646,"local5hTurns":2,"local7dTokens":191750951,"local7dTurns":5456,"note":"Comptage local 5 h / 7 j (~/.claude/projects + Chat)","primary":null,"provenance":"local_estimated","provenanceLabel":"Estimé local","providerId":"claude_code","ready":true,"secondary":null,"updatedAtMs":1798498445717},{"accountSlot":"default","cooldownUntilMs":null,"label":"Codex CLI","local5hTokens":0,"local5hTurns":0,"local7dTokens":0,"local7dTurns":0,"note":null,"primary":null,"provenance":"unavailable","provenanceLabel":"Non exposé","providerId":"codex_cli","ready":true,"secondary":null,"updatedAtMs":1798498445717},{"accountSlot":"default","cooldownUntilMs":null,"label":"Antigravity (agy)","local5hTokens":0,"local5hTurns":0,"local7dTokens":0,"local7dTurns":0,"note":"Quota serveur non exposé par agy 1.5.2 (suivi local)","primary":null,"provenance":"unavailable","provenanceLabel":"Non exposé","providerId":"antigravity_cli","ready":true,"secondary":null,"updatedAtMs":1798498445717}],"threadContext":null,"updatedAtMs":1798498445717}
```

### Sonde 4 — `TC_CHAT_ACCESS_MODE=readonly --compact chat usage --refresh` (`EXIT=2`, bloqué)
```json
{"command":"chat","error":{"code":"command_failed","message":"READONLY_MODE_BLOCKED: la commande CLI « chat usage --refresh » est bloquée car le Chat est en mode Conseil (lecture seule). Passe en mode Studio pour autoriser les modifications.","retryable":null},"ok":false,"schema_version":1}
```

### Sonde 5 — `TC_CHAT_ACCESS_MODE=readonly --compact chat fallback set --mode auto` (`EXIT=2`, bloqué)
```json
{"command":"chat","error":{"code":"command_failed","message":"READONLY_MODE_BLOCKED: la commande CLI « chat fallback set » est bloquée car le Chat est en mode Conseil (lecture seule). Passe en mode Studio pour autoriser les modifications.","retryable":null},"ok":false,"schema_version":1}
```

---

## 5. Vérification explicite des invariants & fichiers protégés

| Invariant (Section 2 du Guide) | Résultat vérifié |
| :--- | :---: |
| 0 octet modifié sur les 11 fichiers protégés (`Cargo.toml`, `Cargo.lock`, `backend/desktop/Cargo.toml`, `backend/desktop/Cargo.lock`, `frontend/desktop-ui/package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs`, `scripts/bridge-watch.ps1`, `Titlebar.svelte`, `StudioTimelineStrip.svelte`, `TextAudioTimeline.svelte`) | **PASS** (`git diff --name-only` = **0 fichier**) |
| `#[allow(dead_code)]` dans `backend/desktop/src/local_chat/` | **PASS** (`0`) |
| `std::process::Command::new` / `Command::new(` dans `backend/desktop/src/local_chat/` | **PASS** (`0`) |
| `#` hex ou `rgba(` dans `local-chat.css` et `local-chat-quota.css` | **PASS** (`0`, vérifié par grep et `parity_contract_tests.rs`) |
| Secret / jeton OAuth recopié dans ce rapport ou les sorties CLI | **PASS** (`0`) |
| `git commit` créé | **PASS** (aucun — `HEAD` inchangé à `2a749bf0`) |
