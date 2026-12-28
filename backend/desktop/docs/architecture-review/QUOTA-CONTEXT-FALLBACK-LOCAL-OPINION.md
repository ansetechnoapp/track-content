# Avis Terrain Local — Quotas, Contexte & Relais de Secours (Chat Multi-Abonnements)

- **Date :** 2026-12-28 · **Auteur :** Agent Local (audit lecture seule stricte sur Windows)
- **Référentiel :** `backend/desktop/docs/architecture-review/QUOTA-CONTEXT-FALLBACK-CLOUD-BRIEF.md`
- **Périmètre :** 0 modification source, 0 build/test `cargo`/`pnpm`, 0 commit Git, 0 secret/jeton recopié.

---

## 0. Verdict global franc (Accord / Désaccord avec le Cloud)

**Accord** sur l'architecture en 2 niveaux (`Context Window` vs `ProviderQuotaSnapshot`), `local_chat.db` autonome, le relais `ask` par défaut, la sanctuarisation de `Titlebar.svelte` (`27 141 o`) et la discipline `100 % tokens.css`. **Désaccord sur 4 points bloquants** révélés par la vérification terrain :

1. **Sonde passive Codex via `~/.codex/sessions/rollout-*.jsonl` cassée ici :** le dossier ne contient que 3 fichiers anciens (468–642 o, zéro `token_count`/`rate_limits`). Dans `state_5.sqlite`, **0/10** des `rollout_path` récents existent sur disque. Les 519 archives sont en `.jsonl.zst` et `Cargo.toml` n'a pas de crate `zstd`.
2. **Sonde `agy.exe 1.5.2` à `TTL 3 min` impossible :** `agy.exe --help` n'expose ni `quota`, ni `usage`, ni `status`, et `agy.exe models` prend **`10 101 ms`** (~10,1 s). Les fichiers locaux `.gemini/antigravity/` ne stockent aucun quota.
3. **Deux pièges fatals sur la `Context Window` :**
   - **Codex :** `last_token_usage.input_tokens` **inclut déjà** `cached_input_tokens` (double-comptage → `144 %`).
   - **Claude :** pic réel observé à **`366 780` tokens** (`claude-opus-5-6`) ; figer `200k` casse l'échelle (`183 %`).
4. **Emplacement de la micro-pilule :** `.lc-header` (`26 px`) à `340 px` de large tronque trop le titre du fil. Mieux vaut la placer à **droite de `.lc-context-strip`** dans `.lc-composer`.

---

## 1. Vérité terrain Windows des 3 CLI (Codex, Antigravity, Claude)

### 1.1 Codex CLI (`codex-cli 0.104.0`)

- **Binaire natif :** `C:\Users\kevin\AppData\Local\pnpm\global\5\.pnpm\@openai+codex@0.104.0-win32-x64\node_modules\@openai\codex\vendor\x86_64-pc-windows-msvc\codex\codex.exe`.
- **`%USERPROFILE%\.codex\` (lecture seule) :**
  - `sessions\` : 3 fichiers (`2025-09-02`, `2026-02-21`, `2026-04-14`, 468–642 o), clés `id, timestamp, instructions[, git]`, `record_type`, `type="message"`. Zéro `token_count` / `rate_limits`.
  - `archived_sessions\` : **519 `.jsonl.zst`** (dernier : `rollout-2026-11-26T15-09-40-01a21830-c308-7e21-a89b-1db95d19b78a.jsonl.zst`, `652 609 o`).
  - `state_5.sqlite` (`7,95 Mo`, 1 898 `threads`) : les 5 plus récents (`2026-12-05`) ont `history_mode='paginated'` ; **0/10** des 10 derniers `rollout_path` existent sur disque.
  - `logs_2.sqlite` (`68,5 Mo`, 1 215 lignes, colonne `feedback_log_body`) : **0** occurrence de `rate_limit`, `quota` ou `token_count`.
  - `thread_history_1.sqlite` (`4,47 Go`) : tables `thread_turns`, `thread_items`, `thread_history_projection_state`, `thread_realtime_items`. Contient la vraie erreur `usageLimitExceeded` (§3).
  - `models_cache.json` (`177 380 o`, `2026-12-28`) : 5 modèles (`gpt-reserve`, `gpt-6-luna`, `gpt-5.6-terra`, `gpt-5.6-luna`, `codex-auto-review`), tous avec **`context_window: 272000`**, `max_context_window: 872000`, `effective_context_window_percent: 95`.
  - `auth.json` (clés seules) : `auth_mode: "chatgpt"`, `OPENAI_API_KEY: null`, objet `tokens` (6 clés), `last_refresh: "2026-12-19T10:02:55.989680100Z"`.
- **Schéma réel `token_count` observé (`rollout-2026-11-26T15-09-40-...jsonl.zst`) :**
  - `type: "event_msg"`, `payload.type: "token_count"`.
  - `payload.info` : `total_token_usage`, `last_token_usage`, `last_usage_includes_reasoning`, `model_context_window: 258400`.
  - `payload.rate_limits` : `limit_id: "codex"`, `limit_name`, `primary` (`used_percent: 31.0`, `window_minutes: 300`, `resets_at`), `secondary` (`used_percent: 5.0`, `window_minutes: 10080`, `resets_at`), `credits` (`has_credits`, `unlimited`, `balance`), `individual_limit`, `spend_control_reached`, `plan_type: "plus"`, `rate_limit_reached_type`.
  - `last_token_usage` : `input_tokens: 187119`, `cached_input_tokens: 185344`, `cache_write_input_tokens: 0`, `output_tokens: 858`, `reasoning_output_tokens: 516`, **`total_tokens: 187977`** (= `input_tokens + output_tokens`).
- **Alerte compatibilité :** `codex features list` échoue sur `0.104.0` : `config.toml:2:26: unknown variant 'max' ... in model_reasoning_effort` (l'app Desktop est plus récente que le CLI pnpm). À traiter hors Lot Q1 sans modifier `config.toml` en silence.
- **Stratégie Q1 (0 nouvelle crate) :** capturer `token_count` et `rate_limits` **directement sur `stdout` de `codex exec --json`** ; balayer passivement uniquement les `.jsonl` **non compressés** (20 plus récents, sans `zstd` ni scan du SQLite 4,47 Go) ; lire `context_window` depuis `models_cache.json` (`< 1 ms`). Si absent : afficher `—` (jamais `0 %`).

### 1.2 Antigravity (`agy.exe 1.5.2`)

- **Binaire :** `%USERPROFILE%\.gemini\bin\agy.exe` (`222 561 944 o`, `agy.version.json`: `"1.5.2"`).
- **Sous-commandes (`--help`) :** `acp`, `agent(s)`, `changelog`, `help`, `install`, `mcp`, `mic-serve`, `models`, `plugin(s)`, `remote-control`, `update`. **Zéro** commande `quota`, `usage` ou `status`.
- **`agy.exe models` :** **`10 101 ms`**, exit `0`. Retourne `Fetching available models...` puis 21 modèles TSV (`gemini-4-neon/carbon/hydrogen`, `gemini-helium`, **plus `claude-opus-5-5-*` et `claude-sonnet-5-5-*`**).
- **Bug existant dans `providers.rs` (`parse_agy_models_output`) :** `"Fetching available models..."` n'est pas filtré → `"Fetching"` devient un faux `model_id` ! À corriger en Q1.
- **Fichiers locaux :** `conversation_summaries.db` (`18,9 Mo`, 455 résumés) et `antigravity_state.pbtxt` (`1 234 o`) ne contiennent ni tokens ni quotas.
- **Stratégie Q1 :** ne pas poller `agy.exe` toutes les 3 min. Capturer tout champ `usage`/erreur émis en `stream-json`, compter les tours/tokens locaux (`Local`), et afficher honnêtement *« Quota serveur non exposé (agy 1.5.2) »*. Sur erreur quota, poser un cooldown temporaire pour le relais.

### 1.3 Claude Code (`claude.exe 2.1.358`)

- **Binaire :** `C:\Users\kevin\.local\bin\claude.exe` (`2.1.358`).
- **`~/.claude/.credentials.json` (`627 o`, `2026-12-28`, clés seules) :** `claudeAiOauth.{accessToken, refreshToken, expiresAt, scopes, subscriptionType: "pro", subscriptionTypeSource: "sign_in", rateLimitTier: "default_claude_ai", accountUuid, organizationUuid}`. **Interdit de rafraîchir/réécrire ce fichier ou d'afficher un jeton.**
- **`~/.claude/stats-cache.json` (`9 175 o`, v5, `2026-12-27`) :** les clés `modelUsage.<m>.contextWindow` et `maxOutputTokens` existent mais **valent toutes `0`**. Inutilisables.
- **`~/.claude/projects/**/*.jsonl` (actifs le `2026-12-28 22:29:52`) :** clés `message.usage` réelles : `input_tokens, cache_creation_input_tokens, cache_read_input_tokens, output_tokens, output_tokens_details, server_tool_use, service_tier, cache_creation, inference_geo, iterations, speed, fallback_credit`.
  - Échantillon (`claude-opus-5-6`) : `input=2`, `cache_read=189059`, `cache_create=40679`, `output=9243` → contexte actif **`229 740`**.
  - Maximums actifs observés (15 derniers JSONL) : `claude-haiku-5-5`: **`191 086`**, `claude-opus-5-6`: **`366 780`**, `claude-sonnet-5-6`: **`366 569`**.
- **Arbitrage Claude (Piste 1 vs Piste 2) :** `reqwest = "=0.12.24"` est déjà dans `Cargo.toml` (0 nouvelle crate), mais l'endpoint OAuth usage Anthropic est non officiel et sujet aux `429`. **Recommandation : Piste 2 locale par défaut** (scan incrémental des JSONL récents + `local_chat.db` sur fenêtres glissantes 5 h / 7 j, badge `Estimé local`), **Piste 1 HTTP strictement opt-in** (cache `5 min`, backoff `429`/`401`, lecture seule sans refresh). Noter aussi `--fallback-model` natif dans `claude --help`.

---

## 2. Calcul exact de la Context Window & pièges à éviter

| Fournisseur | Contexte **actif** du dernier tour (`%`) | Cumul session (info secondaire) | Piège critique |
| :--- | :--- | :--- | :--- |
| **Claude Code** | `input_tokens + cache_read_input_tokens + cache_creation_input_tokens` | Somme dédoublonnée (2 lignes consécutives identiques observées à `12:15:25`) | `input_tokens` **exclut** le cache ; plafond réel `> 200k` (`366 780` observés) et `stats-cache.json` = `0`. |
| **Codex CLI** | `last_token_usage.input_tokens` (**jamais** `+ cached_input_tokens`) | `total_token_usage.total_tokens` | `input_tokens` **inclut déjà** `cached_input_tokens` (`187 119` dont `185 344` cache → `144 %` si double-compté !). |
| **Antigravity** | Dernier relevé `usage` de `stream-json` (schéma à figer sur un tour réel en Q1) | Somme par tour | Afficher `—` si absent plutôt que `0 %`. |

- **Dénominateur dynamique :** pour Codex, `payload.info.model_context_window` (`258 400`), puis `models_cache.json -> context_window` (`272 000`), repli `200 000`. Pour Claude, champ du flux `stream-json` s'il existe, sinon `1M` dès que `[1m]` ou contexte `> 200 000`, sinon `200 000`.
- **Cache hit :** afficher `cache_read / contexte_actif` (Claude) ou `cached_input_tokens / input_tokens` (Codex — `99 %` sur l'exemple réel).
- **Garde-fou `runner.rs` :** ne pas laisser un JSON valide `event_msg`/`usage` tomber dans le repli `delta_text: Some(trimmed)`. Diffuser `chat.stream.usage` en fin de tour ou coalescé.

---

## 3. Relais de secours (`Fallback`) & sécurité mode Conseil vs Studio

- **Motif réel Codex (`thread_history_1.sqlite`, `2026-12-05`) :**
  `"codexErrorInfo": "usageLimitExceeded"` + `"You’ve hit your usage limit. ... or try again at Dec 27th, 2026 3:55 AM."`
  - **Piège :** apostrophe courbe typographique **`’` (`U+2019`)**. Normaliser `’`/`‘` → `'` avant matching et tester en priorité `codexErrorInfo`.
- **Claude & Antigravity :** `rate_limit_events: 0` sur les 15 derniers JSONL Claude. Combiner détection structurée et mots-clés (`429`, `usage limit`, `rate limit`, `quota`, `hit your limit`, `resource_exhausted`, `overloaded`, `try again at`, `resets at`) en séparant `rate_limit_transient` de `quota_exhausted`. Proposer aussi les modèles Claude hébergés sur `agy` comme cible de secours distincte.
- **Sécurité `auto` (`Conseil` vs `Studio`) :** **refuser la bascule automatique aveugle en mode `Studio`.**
  - `auto` autorisé en **`Conseil`** (lecture seule verrouillée) ou en `Studio` **seulement si `tools.is_empty()`** (aucune écriture commencée).
  - Si `tools` non vide en `Studio`, **forcer `ask`** et injecter la liste des outils déjà exécutés dans le prompt de relais (*« vérifie l'état avant toute nouvelle écriture »*). Max 1 relais auto/tour, sans effacer `partial_text`.

---

## 4. Intégration quotas médias 0 € & budgets de modularité

### 4.1 Correction factuelle sur les modules existants

Ils résident dans le **crate desktop** (`backend/desktop/src/editing_studio/`), **pas** dans `crates/tc-studio` :
- `frame_studio/creative_quota.rs` (`9 930 o`) : **trivial (< 25 lignes)** — `CreativePaths::desktop()` et les compteurs numériques (`poof_used`, `flux_neurons_used`, `cloudinary_tx_*`, `imagekit_units_*`) sont déjà `pub`.
- `cloud_stt/quota.rs` (`13 622 o`) : **quasi trivial (~25 lignes)** — seule `remaining_hint() -> String` est `pub` ; ajouter `pub fn snapshot(&self, now: i64)` typé pour ne pas dupliquer le parsing JSON.

### 4.2 Double garde à mettre à jour

`chat.status`, `chat.models.list`, `chat.threads.list` et `chat.threads.get` sont dupliqués dans **`local_chat/guard.rs:42-45`** ET **`workspace_leases/guard.rs:55-58`**. Ajouter `chat.usage.status` et `chat.fallback.get` dans **les deux** fichiers (et exclure `chat.usage.refresh` et `chat.fallback.set`).

### 4.3 Budgets de modularité (tailles exactes mesurées)

| Fichier | Taille | Action / garde-fou |
| :--- | :---: | :--- |
| `local_chat/runner.rs` | `39 273 o` | **Proche 45 Ko** : isoler la logique dans `usage.rs`, câblage minimal (`< 43 Ko`). |
| `local_chat/providers.rs` | `23 375 o` | Fix `"Fetching"` dans `parse_agy_models_output` + `models_cache.json`. |
| `local_chat/store.rs` | `22 080 o` | Tables `chat_thread_usage`, `chat_provider_quota_cache` (`account_slot`), `chat_fallback_policy`. |
| `lib/localChat.svelte.ts` | `21 635 o` | Extraire types/formatters dans `localChatUsage.ts`. |
| `chat/WorkPanelChatView.svelte` | `20 172 o` | Extraire `ChatQuotaPopover.svelte` (< 14 Ko) et `ChatFallbackBanner.svelte` (< 5 Ko). |
| `styles/local-chat.css` | `19 804 o` | **0 `#` hex / 0 `rgba(`** vérifié par `parity_contract_tests.rs:675-682` (créer `local-chat-quota.css` si > 5 Ko ajoutés). |
| `chat/ChatModelPicker.svelte` | `9 728 o` | Micro-lecture `5h 42% · 7j 61%` si connue. |
| `settings/LocalAgentSubscriptionsCard.svelte` | `2 840 o` | Doubles barres, provenance, `Demander | Auto`, ordre, « Actualiser ». |
| `components/Titlebar.svelte` | `27 141 o` | **Ne pas toucher.** |

---

## 5. Avis UX/UI & suggestions de disposition (Clair & Sombre)

- **Emplacement recommandé (panneau droit `340–400 px` dans `WorkPanel.svelte`) :** ne **pas** charger `.lc-header` (`26 px`) où une pilule de ~65 px tronque le titre dès ~12 caractères. Placer à **droite de `.lc-context-strip`** (première ligne de la carte `.lc-composer`, `margin-left: auto`, `20 px` de haut) un **micro-anneau SVG `14×14` + `34%`** (~42 px, sans bordure lourde). Le titre reste intact, l'indicateur siège au point de décision, et `ChatQuotaPopover.svelte` s'ouvre **vers le haut** comme `ChatModelPicker.svelte`.
- **Hiérarchie visuelle `100 % tokens.css` :** anneau neutre `< 70 %` (`--text-secondary` / `--accent`), `--warning` `70–89 %`, `--error` `>= 90 %` ; micro-barres `4 px` dans le popover + repère vertical *pace* `1 px` (temps écoulé sur 5 h / 7 j) pour révéler la cadence.
- **Honnêteté de provenance (`10 px`, `tabular-nums`, `--text-muted`) :** `Serveur · à l'instant`, `Estimé local · 24h`, ou `—` si non exposé (ex. `agy 1.5.2`).
- **Action `Ctx > 75 %` :** bouton *« Nouveau fil avec résumé »* réutilisant `handoff_history` (`4 200` car.) existant.
- **Multi-comptes (Timon) :** V1 = **1 profil par CLI** + colonne `account_slot DEFAULT 'default'` en SQLite pour extensibilité future sans sur-concevoir l'UI.

---

## 6. Tableau décisionnel final & plan recommandé (Lots Q1 / Q2)

| Sujet | Décision | Motif factuel |
| :--- | :---: | :--- |
| Séparation `Context Window` / `ProviderQuotaSnapshot` | **Feu vert** | Clair, zéro confusion entre fil long et abonnement saturé. |
| Sonde Codex `~/.codex/sessions/rollout-*.jsonl` | **À ajuster** | 0/10 récents sur disque, 519 archives `.zst` sans crate `zstd` → capture `exec --json` + `.jsonl` non compressés + `models_cache.json`. |
| Sonde `agy.exe` `TTL 3 min` | **À rejeter (v1)** | Aucune commande quota dans `agy 1.5.2` ; `models` prend `10,1 s`. Compteur local honnête. |
| Fix `"Fetching"` dans `parse_agy_models_output` | **Feu vert (Q1)** | Filtre manquant dans `providers.rs`. |
| Claude : Piste 1 OAuth HTTP vs Piste 2 JSONL | **À ajuster** | Piste 2 locale par défaut (`Estimé local`) ; Piste 1 opt-in sans écriture/refresh token. |
| Formules `Context Window` & plafond `200k` | **À ajuster** | Ne pas double-compter `cached_input_tokens` (Codex) ; ne pas figer `200k` (Claude `366 780`). |
| Détection `quota_exhausted` (`U+2019` + `codexErrorInfo`) | **À ajuster** | Cas réel vérifié dans `thread_history_1.sqlite`. |
| Relais `auto` en mode `Studio` | **À ajuster** | Autorisé seulement en `Conseil` ou si `tools.is_empty()`, sinon forcer `ask` + contexte outils. |
| Quotas médias 0 € (`cloud_stt` + `creative_quota`) | **Feu vert** | Dans `backend/desktop/src/editing_studio/` ; ajouter `snapshot()` dans `cloud_stt/quota.rs`. |
| Gardes lecture seule `chat.usage.status` / `chat.fallback.get` | **À ajuster** | Ajouter dans `local_chat/guard.rs` **et** `workspace_leases/guard.rs`. |
| Micro-jauge dans `.lc-header` | **À ajuster** | Déplacer à droite de `.lc-context-strip` dans `.lc-composer` (popover vers le haut). |
| Sanctuariser `Titlebar.svelte` | **Feu vert** | Déjà `27 141 o`, zéro ajout. |
| `ChatQuotaPopover` + *pace* + « Nouveau fil avec résumé » | **Feu vert (Q2)** | Haute valeur UX, calme, Clair & Sombre `100 % tokens.css`. |
| UI multi-comptes complète | **À reporter** | Réserver `account_slot` en base, livrer V1 simple. |
| `codex config.toml` (`max` vs `0.104.0`) | **À suivre** | Bloquant `codex features list` — investigation séparée hors Q1. |

**Ordre d'exécution proposé :**
- **Lot Q1 (Backend Rust + CLI + RPC + tests hors-ligne, 0 crate) :** `usage.rs` + fix `providers.rs` + tables `store.rs` + câblage minimal `runner.rs` (`< 43 Ko`) + `snapshot()` dans `cloud_stt/quota.rs` + RPC/CLI/registre/`ui-rpc-methods.v1.json` + **les 2 `guard.rs`**.
- **Lot Q2 (UI v2 calme, `100 % tokens.css`) :** `localChatUsage.ts` + `ChatQuotaPopover.svelte` + `ChatFallbackBanner.svelte` + anneau dans `.lc-context-strip` + enrichissement `ChatModelPicker.svelte` & `LocalAgentSubscriptionsCard.svelte` + vérification Clair/Sombre (`340 px` & `400 px`) + `parity_contract_tests.rs`.
