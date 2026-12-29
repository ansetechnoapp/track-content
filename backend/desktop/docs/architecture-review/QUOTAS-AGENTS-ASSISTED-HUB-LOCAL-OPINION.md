# Contre-Analyse Locale & Avis Critique — Quotas « Niveau Terminal », Conscience Agents, Pool Vidéo IA Actif & File Multi-Projets de Prompts Assistés

- **Date :** 2026-12-29
- **Base auditée :** `main @ 6b5a51bf` (dépôt propre, 0 fichier suivi modifié)
- **Auteur :** Agent Local — contre-analyse indépendante et critique en **LECTURE SEULE stricte** sur le poste Windows
- **Référence :** `backend/desktop/docs/architecture-review/QUOTAS-AGENTS-ASSISTED-HUB-CLOUD-BRIEF.md`
- **Garanties respectées :** 0 modification de code source, 0 build `cargo`/`pnpm`, 0 commit Git, 0 jeton/secret/email personnel affiché ou réécrit (`mtime` de `~/.claude/.credentials.json` vérifié inchangé avant/après).
- **Légende des preuves :**
  - `[E]` Exécution / mesure CLI ou HTTP réelle sur le poste Windows
  - `[B]` Binaire / système de fichiers / registre `PATH` Windows
  - `[C]` Lecture directe du code source (`main @ 6b5a51bf`)
  - `[R]` Registre / schéma JSON vérifié
  - `[K]` Budget de modularité Gate 2 / performance / contrainte 0 €

---

## 0. Verdict Global Franc (Accords, Contradictions & Angles Morts du Cloud)

**Direction générale : FEU VERT** sur l'architecture en 4 lots (`A → B → C → D`), sur la sanctuarisation des plafonds anti-100 %-IA (`<= 20 %` durée, hard-block `> 25 %`, max `8` clips = `3` A-roll + `5` B-roll, `mute_ai_audio_by_default = true`), sur la règle d'or **`NO_RESEARCH_DELEGATION`** (zéro délégation à l'humain de la recherche média/info) et sur l'hébergement de la **File Multi-Projets de Prompts Assistés** dans `Gouvernance & Décisions` plutôt qu'un nouvel écran isolé dans la barre latérale.

**En revanche, 9 contradictions factuelles et angles morts critiques** ont été mis au jour sur le poste Windows et dans le code réel. Les ignorer avant de coder provoquerait des blocages UI de ~18 s, des erreurs de quota, des pertes de médias inter-projets et des régressions de tests :

1. **`[B][E]` Latence critique d'`agy 1.6.5 usage --json` (`17 606 ms`, et `11 908 ms` en texte) + absence d'`agy.version.json` :** contrairement à l'hypothèse d'une sonde légère, `agy.exe 1.6.5` met **12 à 17,6 s** à chaque appel car le démon partagé (`agy server status` = `Status: inactive`) n'est pas actif par défaut (`--server` échoue avec `exit=2` en `774 ms`). Tout appel synchrone bloquerait l'UI/RPC près de 20 s. Il faut un worker asynchrone *single-flight* (`AtomicBool`, TTL 10 min, timeout 25 s) poussant le résultat par `EventHub`. De plus, `%LOCALAPPDATA%\agy\bin\` ne contient **aucun `agy.version.json`**, donc `read_agy_version_fast()` renverra `None` sans cache `(version, binary_mtime_ms)`.
2. **`[B][C][E]` Bug jumeau caché sur Codex (`0.104.0` vs `0.180.0`) manqué par le Cloud :** `local_chat/providers.rs::resolve_codex_binary()` priorise le vieux binaire `pnpm` (`codex-cli 0.104.0`, cassé sur `config.toml` avec `unknown variant 'max'`) alors que **`%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` (`codex-cli 0.180.0`, `412,4 Mo`, 1re entrée du `PATH` utilisateur Windows)** est installé et valide (`features list` OK).
3. **`[R][E]` Schéma réel `agy 1.6.5 usage --json` en `snake_case` (et non `camelCase`) :** les champs réels sont `command.data.groups[].buckets[].remaining_fraction` (`0.0..=1.0`) et `reset_time` (omis lorsque `remaining_fraction == 1` sur `3p-5h`). **Aucun champ `plan` (`Google AI Pro`)** n'est émis en `--json`.
4. **`[C][E][R]` Le bug `local_chat/usage.rs:245` corrompt TOUTE utilisation `]0.0, 1.0]` (pas seulement `1.0`) + piège d'expiration du cache `429/401` :** la sonde OAuth Claude (`HTTP 200` en `1 973 ms`) renvoie toujours des pourcentages `0.0..=100.0` (`five_hour.utilization: 0.0`, `seven_day.utilization: 82.0`) plus les nouveaux champs `limits[]`, `meter` et `seven_day_breakdown`. Toute valeur `0.1 %..1.0 %` est multipliée par 100 (`0.8 % → 80 %`, `1.0 % → 100 %`). Et conserver les barres serveur sur `429/401` **sans expirer une fenêtre dont `resets_at_ms <= now`** bloquerait Claude à tort dans `suggest_fallback_target()` (`>= 98.0`).
5. **`[C][R]` Fuite de quota `upsampler` dans `ai_video_pool/quota.rs:241` + chemin réel du module :** le module vit dans **`src/editing_studio/ai_video_pool/`** (et non `src/ai_video_pool/`). Surtout, `upsampler` (`tier: "utility_upscaler"`, `3/j`) déclare `"allowedRoles": ["b_roll_insert"]` et `"supportedModes": ["first_frame_i2v", "text_to_video"]` sans être filtré par `recommend_provider()` : il se ferait donc consommer comme générateur brut, laissant **0 crédit** pour rehausser les clips `480p` (`taaft`/`vheer`).
6. **`[C][R]` Ajouter `Surface::Script` dans `agent_registry/resolve.rs:158` ne suffira PAS seul :** `tools/media-archive-search.mjs`, `tools/openverse-image-search.mjs` et `tools/web_research_py.py` sont **absents** de `catalog_scripts.rs`, et `video.scene-media-acquire` n'a que 3 mots-clés techniques (`["script", "video", "video.scene-media-acquire"]`). De plus, mélanger `Surface::Script` sans priorité `Cli/Live` dans `commands` risque de casser le test unitaire `retouching_a_title_offers_edits_rather_than_audits` (`resolve.rs:365`).
7. **`[C]` Trois pièges critiques dans `native_downloads.rs` & `media_import.rs` pour l'auto-routage Lot C :**
   - `DownloadState` lie par défaut le téléchargement au **projet actif du Studio** (`project_history`), ce qui enverrait le média dans le mauvais projet en mode multi-projets ;
   - Les téléchargements `blob:` / CDN peuvent perdre le domaine du site dans `page_url`, mais CEF fournit **`page_id: i32` (`page_id_at_start`)** dès `Event::DownloadStarted` — il faut armer une **file FIFO par `(page_id, provider_hosts)`** pour enchaîner 4 prompts d'un même site sans collision ;
   - **Correction importante du Brief §3.2 :** les images IA générées doivent atterrir dans **`medias/<folderId>/02_generations/flow_images/`** (`ProjectMediaCategory::FlowImages`), **jamais** dans `01_sources/images/` (ce qui violerait la sanctuarisation `01_sources/` vs `02_generations/` de `memory/agents/02`).
8. **`[C][K]` Dépôt Agent Cloud (Lot C) : préférer `_assisted_inbox/` à la racine Drive (modèle `vision_missions/inbox_watcher.rs`) plutôt que `docs/gemini_bridge/` par projet :** évite de grossir `google_drive/editing_bridge.rs` (`70,8 Ko`) et évite toute synchro 3-voies lourde par projet.
9. **`[C]` Fausse métrique `12 / 14` dans `Connexions & Clés API` + double montage de `PlannerReviewPolicyBar` :** les 2 services comptés « non configurés » sont `google_flow` (codé en dur `configured: false` dans `connections_hub/mod.rs:150` alors qu'il est `cef_session` 0 clé !) et `pexels` (API suspendue en amont, CEF prêt). Et les « 5 barres empilées » du Planificateur proviennent notamment d'un **double montage** de `PlannerReviewPolicyBar` (`PlannerCanvasScreen.svelte:101` + `PlannerNicheForgeView.svelte:101`) ainsi que d'un sélecteur mort `.pc-top` dans `PlannerCanvasStage.svelte:47`.

---

## 1. Point 1 — Terrain `Antigravity CLI 1.6.5` vs `1.5.2` (et découverte `Codex 0.180.0`)

### 1.1 Inventaire complet des binaires sur le poste Windows `[B][E]`

| Outil | Chemin exact | Taille | Date | Version mesurée | Statut / observation |
| :--- | :--- | ---: | :--- | :--- | :--- |
| **Antigravity CLI (vieux)** | `%USERPROFILE%\.gemini\bin\agy.exe` | `222 561 944` o | `06/11/2026 22:02` | `1.5.2` (`agy.version.json`) | **Choisi à tort** par `providers.rs`. Aucune sous-commande `usage`. Fichier résiduel `.new` (`1 800 998` o, `28/12/2026 22:50`) d'une mise à jour interrompue. |
| **Antigravity CLI (actuel)** | `%LOCALAPPDATA%\agy\bin\agy.exe` | `334 714 944` o | `29/12/2026 08:04` | **`1.6.5`** | 2ᵉ entrée du `PATH` utilisateur (`HKCU\Environment\Path`). **Aucun `agy.version.json`**. Expose `usage` (`--json`), `server`, `login`, `logout`, `conversations`, `agentview`. |
| Antigravity App Desktop | `%LOCALAPPDATA%\Programs\Antigravity\Antigravity.exe` | `246 746 776` o | `24/12/2026 03:21` | `44.9.1` | Electron Desktop (`resources\bin\agy-desktop-helper.exe`, `agy-desktop-rtc.exe`). Aucun `agy.exe`. |
| Antigravity IDE | `%LOCALAPPDATA%\Programs\Antigravity IDE\` | — | `11/11/2026` | — | Aucun `agy.exe`. |
| **Codex CLI (vieux, pnpm)** | `%LOCALAPPDATA%\pnpm\global\...\codex.exe` (via `pnpm\codex.CMD`) | — | — | `0.104.0` | **Choisi à tort** par `resolve_codex_native_vendor_exe()`. Échoue sur `config.toml` (`unknown variant 'max'`). |
| **Codex CLI (actuel, natif)** | `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` | `412 357 936` o | `23/12/2026 01:45` | **`0.180.0`** | **1re entrée du `PATH` utilisateur.** `codex.exe features list` réussit sans erreur (`exit=0`). |

*Note environnement `[B]` :* dans un shell hérité ouvert avant la mise à jour du `PATH` utilisateur, `where.exe agy` ne trouve pas `agy`, mais le registre `HKCU\Environment\Path` contient bien dans l'ordre `C:\Users\kevin\AppData\Local\Programs\OpenAI\Codex\bin;C:\Users\kevin\AppData\Local\agy\bin;...`. Il ne faut donc **pas** se fier uniquement au `PATH` hérité du processus parent Desktop.

### 1.2 Cause racine dans `local_chat/providers.rs` & correctif exact `[C]`

- `resolve_antigravity_binary()` (`providers.rs:146-166`) teste `~/.gemini/bin/agy.exe` **en premier** et ignore totalement `%LOCALAPPDATA%\agy\bin\agy.exe`.
- `resolve_codex_binary()` (`providers.rs:137-143`) appelle `resolve_codex_native_vendor_exe()` (qui fouille `pnpm`/`npm`) **avant** `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` et `PATH`.
- `read_agy_version_fast()` (`providers.rs:168-177`) ne lit que `agy.version.json`, **absent** de `%LOCALAPPDATA%\agy\bin\`.
- **Correctif recommandé (zéro sous-processus sur le chemin chaud `< 2 ms`) :**
  1. Pour **Antigravity**, collecter tous les binaires existants (`%LOCALAPPDATA%\agy\bin\agy.exe`, `PATH`, `%USERPROFILE%\.gemini\bin\agy.exe`, `Programs/Antigravity/bin/agy.exe`, `Programs/Antigravity IDE/bin/agy.exe`) et élire le fichier régulier ayant le **`mtime` le plus récent** (résout immédiatement `1.6.5` > `1.5.2` et survit aux futures migrations de dossier).
  2. Pour **Codex**, inclure `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` et les `.exe` natifs trouvés dans `PATH` (en excluant `.cmd`/`.ps1` wrappers tant qu'un `.exe` existe) dans la même élection par **`mtime` le plus récent** (`0.180.0` > `0.104.0`).
  3. Mettre en cache `(binary_path, binary_mtime_ms, version, models)` dans `chat_provider_cache` afin de ne lancer `agy --version` qu'une seule fois lorsque `mtime` change (ou si `agy.version.json` manque).
  4. **Bonus `models` `[E]` :** `agy.exe 1.6.5 models` (`6 948 ms`) retourne `23` modèles dont `gemini-4-neon-{low,medium,high,xhigh}`, `gemini-4-carbon-{low,medium,high}`, `gemini-helium-{low,medium,high,xhigh}`, `gemini-4-hydrogen-{low,medium,high,xhigh}`, `gemini-pro-orchestrator-neon`, `gemini-pro-orchestrator`, `claude-opus-5-5-{low,medium,high}`, `claude-sonnet-5-5-{low,medium,high}`. Les IDs par défaut dans `curated_models_for(PROVIDER_ANTIGRAVITY)` (`providers.rs:274` : `"gemini-4-neon"`, `"carbon"`, `"hydrogen"`) devraient être alignés sur les slugs exacts (`gemini-4-neon-medium`, `gemini-4-carbon-high`, `gemini-4-hydrogen-low`) avec repli sur le cache découvert.

### 1.3 Latences mesurées & schéma JSON exact d'`agy.exe 1.6.5 usage` `[E][R]`

| Commande | Exit | Latence mesurée | Résultat observé |
| :--- | ---: | ---: | :--- |
| `agy.exe usage` (texte TSV) | `0` | **`11 908 ms`** | 4 lignes TSV : `Gemini Models` Weekly `82%` / `2027-01-02T23:02:22Z`, 5h `90%` / `2026-12-30T01:08:30Z` ; `Claude and GPT models` Weekly `50%` / `2027-01-02T18:14:11Z`, 5h `100%` (champ date vide). |
| `agy.exe usage --json` | `0` | **`17 606 ms`** | JSON structuré complet (`command.name == "usage"`), **0 jeton, 0 email**. |
| `agy.exe server status` | `0` | `974 ms` | `Status: inactive` (aucun démon partagé ne tourne par défaut). |
| `agy.exe usage --json --server` | `2` | `774 ms` | Échoue immédiatement faute de serveur partagé actif. |
| `agy.exe models` | `0` | `6 948 ms` | `Fetching available models...` puis 23 lignes TSV. |

**Schéma JSON exact (`agy.exe 1.6.5 usage --json`) — 100 % `snake_case`, sans champ `plan` :**

```json
{
  "conversation_id": "",
  "status": "SUCCESS",
  "response": "<équivalent TSV>",
  "duration_seconds": 0,
  "num_turns": 0,
  "usage": { "input_tokens": 0, "output_tokens": 0, "thinking_tokens": 0, "cache_read_tokens": 0, "total_tokens": 0 },
  "command": {
    "name": "usage",
    "data": {
      "description": "...",
      "groups": [
        {
          "name": "Gemini Models",
          "description": "Models within this group: Gemini Neon, Gemini Carbon, Gemini Helium, Gemini Hydrogen, Orchestrator (Neon), Orchestrator (Carbon)",
          "buckets": [
            { "id": "gemini-weekly", "name": "Weekly Limit Remaining", "description": "...", "window": "weekly", "remaining_fraction": 0.824296772480011, "reset_time": "2027-01-02T23:02:22Z" },
            { "id": "gemini-5h",     "name": "Five Hour Limit Remaining", "description": "...", "window": "5h", "remaining_fraction": 0.8954251408576965, "reset_time": "2026-12-30T01:08:30Z" }
          ]
        },
        {
          "name": "Claude and GPT models",
          "description": "Models within this group: Claude Opus 5.5, Claude Sonnet 5.5",
          "buckets": [
            { "id": "3p-weekly", "name": "Weekly Limit Remaining", "description": "...", "window": "weekly", "remaining_fraction": 0.5, "reset_time": "2027-01-02T18:14:11Z" },
            { "id": "3p-5h",     "name": "Five Hour Limit Remaining", "window": "5h", "remaining_fraction": 1 }
          ]
        }
      ]
    }
  }
}
```

**Architecture de sonde obligatoire (pour ne jamais geler l'interface) :**
- **Interdiction absolue** d'appeler `agy.exe usage --json` en synchrone dans `compute_usage_status_fast()` ni même en bloquant un RPC de popover pendant 17,6 s.
- **Sonde asynchrone *single-flight* :** un `AtomicBool` (`AGY_USAGE_IN_FLIGHT`) empêche les appels concurrents ; `refresh_usage_blocking()` retourne immédiatement l'état en cache (`< 5 ms`, avec flag `refreshingProviders: ["antigravity_cli"]`) et détache un thread qui lance `agy.exe usage --json` (timeout `25 s`, TTL cache `10 min`, `background_command`), persiste `model_groups_json` dans `chat_provider_quota_cache` (via `ALTER TABLE ... ADD COLUMN model_groups_json TEXT` idempotent dans `local_chat/store.rs`, **0 octet** dans `storage/mod.rs`), puis diffuse `chat.usage.updated` sur `EventHub`.
- **Calcul exact :** `used_percent = round1(((1.0 - remaining_fraction) * 100.0).clamp(0.0, 100.0))` ; `primary` = `gemini-5h` (`window_minutes = 300`), `secondary` = `gemini-weekly` (`window_minutes = 10_080`), **plus** `modelGroups[]` exposant les deux familles séparément (*Gemini* vs *Claude & GPT*) — et ne pas prétendre afficher `Google AI Pro` tant qu'une source locale/CLI ne le renvoie pas.

---

## 2. Point 2 — Terrain `Claude Code 2.1.358`, Bug `v <= 1.0` & Sonde OAuth

### 2.1 Binaire & réponse réelle OAuth (lecture seule stricte, 0 secret) `[B][E][R]`

- **Binaire :** `C:\Users\kevin\.local\bin\claude.exe` (`328 540 832` o, `24/12/2026`), version mesurée : **`2.1.358 (Claude Code)`**.
- **Clés de `~/.claude/.credentials.json` (aucune valeur affichée) :** racine `claudeAiOauth` → `accessToken`, `refreshToken`, `expiresAt`, `scopes`, `subscriptionType`, `subscriptionTypeSource`, `rateLimitTier`, `accountUuid`, `organizationUuid`. `mtime` vérifié **identique** avant et après la sonde (`2026-12-29T14:31:44.0356013Z`).
- **Endpoint vérifié :** `GET https://api.anthropic.com/api/oauth/usage` avec `anthropic-beta: oauth-2025-04-20` et `User-Agent: claude-code/2.1.358` → **`HTTP 200` en `1 973 ms`**.
- **Schéma réel pertinent retourné (100 % anonyme) :**
  - `five_hour`: `{ utilization: 0.0, utilization_precise: 0.0, resets_at: null, locked_reason: null }`
  - `seven_day`: `{ utilization: 82.0, utilization_precise: 82.0, resets_at: "2026-12-31T02:00:00+00:00", locked_reason: null }`
  - `seven_day_opus`: `null`, `seven_day_sonnet`: `null`, `seven_day_cowork`: `null` (à parser optionnellement si non-nuls)
  - `extra_usage`: `{ is_enabled: false, spend_limit_reached: false, monthly_limit: null, used_credits: null, utilization: null }`
  - **Nouveaux champs structurés exploitables :**
    - `limits[]` : `[{ kind: "session", group: "session", percent: 0, percent_precise: 0.0, severity: "normal", resets_at: null, is_active: false }, { kind: "weekly_all", group: "weekly", percent: 82, percent_precise: 82.0, severity: "warning", resets_at: "2026-12-31T02:00:00+00:00", is_active: true }]`
    - `meter` : `{ show_from: 70.0, warning: 75.0, critical: 90.0 }` (seuils officiels d'alerte couleur !)
    - `seven_day_breakdown` : `{ rows: [{ key: "claude_code", display_name: "Claude Code", percent: 98, percent_of_limit: 81 }, { key: "chat", display_name: "Chats", percent: 2, percent_of_limit: 1 }] }`

### 2.2 Preuve exacte du bug `local_chat/usage.rs:240-250` `[C]`

```rust
// local_chat/usage.rs:243-249
let pct = if v <= 1.0 && obj.get("utilization").is_some() && v > 0.0 {
    v * 100.0
} else {
    v
};
```

**Le bug est plus large que le cas `1.0` décrit par le Brief :** comme Anthropic renvoie toujours `utilization` en **échelle `0.0..=100.0`** (prouvé par `0.0` et `82.0`), **toute utilisation réelle dans `]0.0, 1.0]` est multipliée par 100** (`0.4 % → 40.0 %`, `0.8 % → 80.0 %`, `1.0 % → 100.0 %`), ce qui déclenche faussement l'exclusion `>= 98.0` dans `suggest_fallback_target()` (`usage.rs:1098`) !

**Correctif exact :** supprimer toute heuristique sur la magnitude de `v`. Séparer deux fonctions pures strictes :
- `parse_percent_window_0_100(...)` pour Claude (`utilization_precise` / `utilization` / `percent_precise`) et Codex (`used_percent` / `usedPercent`) ;
- `parse_remaining_fraction_window_0_1(...)` pour Antigravity (`remaining_fraction` → `(1.0 - f) * 100.0`).

### 2.3 Durcissement de la sonde Claude & effet de bord de la garde `429/401` `[C]`

1. **Pré-contrôle local `expiresAt` (`< 1 ms`, 0 écriture) :** avant d'ouvrir le client HTTP, lire `claudeAiOauth.expiresAt` (ms Unix). Si `expiresAt <= now_ms()`, **ne pas envoyer de requête HTTP vouée à un `401`** ; conserver le cache non expiré et afficher `Jeton OAuth expiré · ouvrir Claude Code`.
2. **`User-Agent` dynamique :** utiliser la version détectée de `claude.exe` (`claude-code/2.1.358`, fallback `claude-code/2.1`) au lieu du `"claude-code/2.1"` figé (`usage.rs:782`).
3. **Effet de bord découvert sur la conservation du cache après `429/401` :** le Brief propose de ne plus écraser `primary`/`secondary` par `None` sur `429/401`. **Attention :** si le dernier relevé serveur indiquait `used_percent = 99.0` avec `resets_at_ms` désormais dépassé (`resets_at_ms <= now`), le conserver tel quel **empêcherait indéfiniment `suggest_fallback_target()` (`usage.rs:1098`) de basculer vers Claude**, alors que sa fenêtre a déjà été remise à zéro !
4. **Règle propre (0 effet de bord) :**
   - Helper `retain_unexpired_window(win, now)` : conserve la fenêtre **seulement si** `win.resets_at_ms.is_none_or(|r| r > now)`.
   - L'appliquer à la fois dans `refresh_usage_blocking()` lors d'un `429`/`401`/timeout (en gardant `provenance = "server"` + note horodatée `Dernier relevé serveur · cooldown 429`), dans `scan_codex_uncompressed_rate_limits()` (`usage.rs:564` — qui garde actuellement jusqu'à `+ WINDOW_7D_MS` !) et dans `suggest_fallback_target()` (`usage.rs:1098`).
5. **Ergonomie Opt-in :** la case `Sonde serveur Claude OAuth` est aujourd'hui cachée en bas du popover sous le relais. Puisque la sonde est strictement lecture seule, protégée par `expiresAt` et cooldown 5 min, placer un bouton discret 1-clic `Activer % serveur` directement sur la carte Claude (et garder la case en Réglages).

---

## 3. Point 3 — Architecture du Lot B (`runner.rs`, `resolve.rs`, `ai_video_pool`, scripts HTTP 2026 & `capture-web-proof`)

### 3.1 Tailles exactes vérifiées sur disque `[K]`

| Fichier (chemin réel) | Taille | Remarque |
| :--- | ---: | :--- |
| `backend/desktop/src/local_chat/runner.rs` | `48 334` o (`47,2 Ko`) | Large marge sous `200 Ko` |
| `backend/desktop/src/agent_registry/resolve.rs` | `15 191` o (`14,8 Ko`) | Très propre |
| `backend/desktop/src/editing_studio/ai_video_pool/planner.rs` | `18 746` o (`18,3 Ko`) | *(chemin corrigé vs Brief)* |
| `backend/desktop/src/editing_studio/ai_video_pool/quota.rs` | `9 623` o (`9,4 Ko`) | *(chemin corrigé vs Brief)* |
| `backend/desktop/src/editing_studio/ai_video_pool/mod.rs` | `13 621` o (`13,3 Ko`) | *(chemin corrigé vs Brief)* |
| `backend/desktop/src/editing_studio/ai_video_pool/tests.rs` | `18 062` o (`17,6 Ko`) | 7 tests unitaires existants |
| `backend/desktop/src/agent_registry/catalog_cli_ai_video.rs` | `6 881` o (`6,7 Ko`) | Mots-clés incomplets |
| `backend/desktop/src/agent_registry/catalog_scripts.rs` | `8 794` o (`8,6 Ko`) | Scripts HTTP absents |

### 3.2 `local_chat/runner.rs::compose_turn_prompt` & Mode Conseil `[C]`

- **Feu vert** pour un préambule compact (~450 o) en mode `studio` verrouillant la boucle : `agent resolve --task` → `active-planner next` → pipelines natifs 0 € (`video:scene-media`, `frame-studio`, `ai-video`, `cloud_stt`, `vault`, `Cloudflare flux-1-schnell`) → `capability-lab` `software_gap` si vrai manque moteur (jamais de script jetable).
- **Bug de troncature trouvé à `runner.rs:373` :** `compact.chars().take(1_200)` coupe `studio_context` au milieu d'un objet JSON, le rendant parfois invalide.
- **Solution propre pour Claude Mode Conseil (`--tools Read,Glob,Grep`) :** sans ouvrir aucun droit shell/écriture, enrichir `start_turn()` en Rust pur (`< 2 ms`, 0 sous-processus, lecture seule) avec un bloc condensé (~350 o) `[État Projet & Ressources 0 €]` contenant : (a) l'étape active d'`ActivePlannerStore` (`step_key` + `phase` + `title`), (b) un résumé 1 ligne de `ai_video_pool::quota::quick_pool_status()` (ex. `Flow 5/5 · LoreMotion 12/12 · TAAFT 100/100 · Pause pointe: non`), (c) les chemins des 6 routeurs `.agents/skills/tc-domain-*/SKILL.md` que Claude Conseil **peut** lire directement via `Read`.

### 3.3 `agent_registry/resolve.rs` & `catalog_scripts.rs` `[C][R]`

**Contradiction partielle avec le Brief §2.7 :** changer uniquement `vec![Surface::Cli, Surface::Live]` en `vec![Surface::Cli, Surface::Live, Surface::Script]` dans `resolve.rs:158` **ne fonctionnera pas** pour trois raisons vérifiées dans le code :
1. **`tools/media-archive-search.mjs`, `tools/openverse-image-search.mjs` et `tools/web_research_py.py` ne sont pas déclarés** dans `catalog_scripts.rs` (seuls les `MODULES` + 5 helpers `agent-control.mjs` y figurent).
2. **`video.scene-media-acquire`** reçoit uniquement `["script", "video", "video.scene-media-acquire"]` comme `keywords` (`catalog_scripts.rs:64-68`), donc il perd face à des requêtes en français (*« chercher images libres sans navigateur »*).
3. **Risque de régression de test :** `resolve.rs:365` (`retouching_a_title_offers_edits_rather_than_audits`) exige `ids[0] == "cli.editing_studio.motion.craft_update"`.

**Correctif exact :**
- Garder `commands` strictement sur `Cli` + `Live` (max 3), et ajouter un champ dédié **`"scripts"`** (max 2 entrées `Surface::Script` pertinentes) placé en **première cible de rognage** dans `fit()` (`MAX_RESPONSE_BYTES = 4_096`).
- Déclarer explicitement dans `catalog_scripts.rs` les scripts zéro-navigateur avec mots-clés FR/EN riches : `video:scene-media`, `media-archive-search.mjs`, `openverse-image-search.mjs`, `web_research_py.py` (et `capture-web-proof` une fois créé).
- Enrichir `KEYWORDS` dans `catalog_cli_ai_video.rs:6-17` avec `taaft`, `vheer`, `zsky`, `upsampler`, `firefly`, `upscale`, `i2v`, `veo`, `ltx`, `flow`, `480p`, `720p`, `text_to_video`.

### 3.4 `ai_video_pool/planner.rs` & `quota.rs` — repli `taaft` + garde `upsampler` `[C][R]`

- **Bug confirmé à `planner.rs:113` :** `let mode = spec.map_or(AiVideoMode::FirstFrameI2v, |s| s.mode);` élimine systématiquement `taaft` (`supportedModes: ["text_to_video"]`, `100/j`) dès qu'aucune spec explicite n'est fournie.
- **Piège critique trouvé dans `quota.rs:241` :** `upsampler` (`tier: "utility_upscaler"`, `3/j`, `priority: 8`) déclare `allowedRoles: ["b_roll_insert"]` et `supportedModes: ["first_frame_i2v", "text_to_video"]`. Comme `eligible()` ne filtre pas `spec.tier != "utility_upscaler"`, `recommend_provider()` peut **épuiser les 3 crédits d'upscale en génération brute** !
- **Correctif validé (0 régression sur les 7 tests de `ai_video_pool/tests.rs`) :**
  1. Dans `quota.rs::recommend_provider()`, exclure `spec.tier == "utility_upscaler"` sauf si `preferred_id == Some(spec.id.as_str())`.
  2. Dans `planner.rs`, pour **`AiVideoRole::ARollHero`**, conserver `FirstFrameI2v` strict (jamais de `480p` ni `text_to_video` nu). Pour **`AiVideoRole::BRollInsert`** sans `spec` explicite :
     - tenter d'abord `FirstFrameI2v` (priorité `google_flow` hors pointe → `loremotion` → `hf_zerogpu` → `zsky` → `vheer`), en préférant les fournisseurs `720p+` quand une image ancre est présente ;
     - si aucun fournisseur I2V `720p+` n'est disponible (ex. pause pointe Flow `15h–18h WAT` + quotas `loremotion`/`hf_zerogpu`/`zsky` épuisés) **ou** s'il n'y a pas d'image ancre, basculer automatiquement sur **`AiVideoMode::TextToVideo` (`taaft`, `100/j`)**.
     - *Compatibilité tests :* `target_medium_ai_video_clip_is_detected_without_explicit_spec` (`tests.rs:451`, testé à 09h00 UTC hors pointe) reste inchangé (`google_flow`), et `quota_store_enforces_wat_peak_pause_and_daily_resets` (`tests.rs:149`) reste 100 % vert. Ajouter 2 nouveaux tests : repli `b_roll_insert → taaft` + non-consommation d'`upsampler` comme générateur primaire.
  3. Ajouter sur `PlannedAiVideoBeat` : `needs_upscale: bool` (vrai si `max_resolution == "480p"`), `recommended_upscaler: Option<String>` (`"upsampler"` si dispo, sinon `None`), et `dispatch_strategy: &'static str` (`"background_batch"` pour `taaft` et `colab_gpu_notebook`, `"on_demand"` sinon).
  4. Ajouter **`vidou`** (`vidou.ai`, `www.vidou.ai`) à `blacklistedProviders` dans `resources/editing-studio/ai-video-providers.v1.json`.
  5. Enregistrer un ticket **`software_gap`** dans *Capability Lab* pour **Agnes AI Free API** (en attente de validation clé + étanchéité juridique vis-à-vis de `app.pavo-ai.work`).
  6. **Verrous anti-100 %-IA intacts :** `maxAiVideoSharePct = 20`, `hardBlockAiVideoSharePct = 25`, `maxAiVideoClips = 8` (`3` A-roll + `5` B-roll), `mute_ai_audio_by_default = true`.

### 3.5 Audit des 3 scripts HTTP (hygiène fin 2026) & `capture-web-proof` `[C]`

- **Zéro dépendance Google Custom Search API (fermeture 01/01/2027) :** vérifié dans `tools/web_research_py.py:92` (`ddgs` avec fallback `auto → bing → wikipedia` + `trafilatura`).
- **Défauts réels à corriger :**
  - `tools/media-archive-search.mjs` (`L21, L53, L154, L255`) : `UA` contient une URL GitHub inexistante (`https://github.com/track-content`), n'envoie pas `Api-User-Agent`, n'effectue qu'un seul retry fixe à `750 ms` en ignorant `Retry-After` et les `403`, et enchaîne jusqu'à 25 requêtes `N+1` sans temporisation sur `Internet Archive` et `Met Museum`.
  - `tools/openverse-image-search.mjs` (`L96-102, L159`) : `User-Agent` minimal sans URL/contact, **0 retry/backoff** sur `429`/`5xx`, écriture `flag: 'wx'` sans `--append`.
  - `tools/web_research_py.py` (`L117`) : `urllib.request.urlopen` brut sans retry ni respect `Retry-After` dans `cmd_web_extract`.
- **Action `capture-web-proof` (CEF 1920×1080) pour *BenchLab* :** **Feu vert fort.** `agent-control/cdp.mjs` expose déjà `screenshot`. Ajouter une sous-commande bornée `node backend/desktop/agent-control.mjs capture-web-proof --url <https://...> --project-id <folderId>` (viewport `1920×1080`, délai réseau max `8 s`, écriture directe dans `medias/<folderId>/01_sources/references/`, calcul `sha256` + provenance `official_web_proof_capture`).
- **Synchronisation des skills `[C]` :** `.agents/skills/tc-domain-media-research/references/web_media_research_router.md` est **généré** depuis `backend/desktop/resources/editing-studio/visual-skills/web_media_research_router.{json,md}` par `editing_studio/skills_export.rs` (`MANAGED_MARKER = "source: track-content-desktop"`, 41 skills → 6 routeurs). **Corriger le fichier source Rust** puis lancer `editing-studio skills sync-agent-standard`, jamais éditer `.agents/skills/tc-domain-*` directement.

---

## 4. Point 4 — Actions Navigateur Lentes/Fragiles vs File Assistée (Seuils Chiffrés)

Sur la base du code réel lu dans `agent-control/{flow-page.mjs, flow-commands.mjs, flow-batch-plan.mjs, flow-collect.mjs, broll-commands.mjs, browser-ensure.mjs}` :

| Action / Fournisseur | Mode recommandé | Preuve code / seuil chiffré | Règle d'escalade |
| :--- | :--- | :--- | :--- |
| Recherche facts, presse, YT transcripts (`web_research_py.py`) | **100 % Agent seul** | HTTP pur `1–8 s`, 0 navigateur | **Interdit** en File Assistée |
| Archives, musées, icônes, Openverse, Pixabay API (`video:scene-media`, `media-archive-search.mjs`) | **100 % Agent seul** | API JSON 0 €, cache 24 h Pixabay | **Interdit** en File Assistée |
| TTS / STT / Flux / Poof / Cloudinary / ImageKit | **100 % Agent seul** | API Rust natives 0 € | **Interdit** en File Assistée |
| B-roll stock CEF (`Pexels`, `Mixkit`, `Coverr`) via `broll-search` / `broll-collect` | **Agent seul par défaut** | `broll-commands.mjs:115,157` : timeout nav `20 s`, scroll `3 × 400 ms` | Uniquement micro-carte `unlock_gate` si `human_verification_required` (Turnstile) — jamais la recherche |
| Capture de page officielle (`capture-web-proof`) | **100 % Agent seul** | CDP `screenshot` `<= 8 s` | Uniquement `unlock_gate` si CAPTCHA |
| **Google Flow Images (`flow-batch-plan`)** | **Agent d'abord → escalade auto** | `browser-ensure.mjs:7` a un timeout défaut de `90 s` (trop long) | Basculer vers File Assistée si : (1) `loading` / boot CEF **`> 45 s`** ; (2) **`>= 2` échecs consécutifs** de qualification DOM (`editor_not_visible` / `image_mode_not_verified`) ; (3) `login_required` / `human_verification_required` / `manual_handoff`. **Sur `quota_exhausted`, ne pas enfiler sur Flow : rerouter vers `Cloudflare Flux` / `LoreMotion`.** |
| **Google Flow Vidéo (`Veo 3.1 Lite`, 5/j)** | **File Assistée directe (en l'état)** | **`flow-page.mjs:5,297,418`** : `classifyFlowPage()` ne qualifie **que le mode Image** (`explicitImageMode()`) et renvoie `unqualified` en mode Vidéo ! | Tant qu'un pilote vidéo dédié et testé n'existe pas, 15 s d'humain valent mieux qu'un tir bot `x4` (40 crédits gaspillés). |
| **Sites `cef_guided`** (`LoreMotion`, `TAAFT` file 18–20 min, `HF ZeroGPU` 3/j, `Adobe Firefly` 1/j, `Vheer` purge 6 h, `ZSky` piège essai Pro, `Upsampler` 3/j) | **File Assistée directe (`0 s` d'essai bot)** | Aucun pilote DOM dans `agent-control/`, quotas ultra-rares ou files longues | **Cas d'usage n° 1 de la File.** L'agent enfile en 50 ms et poursuit Voix / LiveScene / Archives en parallèle. |

---

## 5. Point 5 — Architecture SSOT, UI & Auto-Routage CEF Blindé (Lot C)

### 5.1 Stockage SSOT : module autonome `src/assisted_prompts/` `[C][K]`

- **Choix retenu :** créer `backend/desktop/src/assisted_prompts/{mod.rs, store.rs, router.rs, drive_inbox.rs}` utilisant `Database::open()` avec `ensure_schema(&conn)` (`CREATE TABLE IF NOT EXISTS assisted_prompt_jobs` + `assisted_prompt_events`).
- **Pourquoi ce choix gagne sur `ai_video_pool` et `autopilot` :**
  - **0 octet** ajouté dans `src/storage/mod.rs` (`140,7 Ko`) ;
  - Sauvegarde automatique incluse dans les snapshots SQLite WAL Backblaze B2 ;
  - Découplé d'`autopilot` : une carte `pending` ne place **jamais** le run en `waiting_human` bloquant ;
  - L'enum Rust fermé `AssistedJobKind` (`AiVideoClip | AiImagePlate | VideoUpscale | FlowBatchImages`) implémente matériellement **`NO_RESEARCH_DELEGATION`** dès la désérialisation + vérifie `provider_id` contre `load_builtin_registry()` (`VerifiedCommercial` uniquement) et les plafonds `EpisodeAiCaps` (`<= 20 %`, max `8` clips).

### 5.2 Emplacement UI : 5ᵉ onglet dans `GovernanceScreen.svelte` + 2 raccourcis `[C][K]`

- `GovernanceScreen.svelte` ne pèse que **`8 267` o (`8,1 Ko`)** — intégration immédiate et cohérente à côté de `À trancher` et `File Cloud` (`VisionMissionQueuePanel.svelte`).
- Créer `src/components/assisted/AssistedPromptQueuePanel.svelte`, `AssistedPromptCard.svelte`, `src/lib/assistedPrompts.svelte.ts` et `src/styles/assisted-prompts.css` (**0 ligne** dans `shell.css`).
- **Ergonomie « zéro réflexion » :** portée `Tous les projets` par défaut + groupement par **Site / Fournisseur** (`Google Flow`, `LoreMotion`, `TAAFT`, `Vheer`, `ZSky`, `HF ZeroGPU`, `Upsampler`) pour coller 4 prompts de 2 projets différents en une seule session d'onglet.
- **2 raccourcis à fort impact à ajouter :**
  1. Un bandeau compteur compact dans `StudioVisualsView` (*« 3 clips assistés en attente · Ouvrir la File »*) ;
  2. Une **pilule d'armement en direct dans la barre de l'écran `Navigateur` (CEF)** : `🎯 Réception armée : 00000021 · Beat p3 (1/4) · [Copier suivant] [Désamorcer]`.

### 5.3 Auto-routage CEF sans collision inter-projets (`native_downloads.rs` + `media_import.rs` + `provider_provenance.rs`) `[C]`

Trois faits exacts lus dans le code imposent une conception rigoureuse :
1. `native_downloads.rs:572-615` résout aujourd'hui le projet via `project_context_at_download(project_history, started_at_us)` — soit le **projet actif du Studio**, pas celui de la carte !
2. Les téléchargements `blob:` / CDN ne portent pas toujours l'hôte du fournisseur dans `page_url`, mais CEF fournit systématiquement **`page_id: i32`** (`Event::DownloadStarted`).
3. **`media_import.rs:288-295,695-720` dépose déjà** les vidéos dans `medias/<folderId>/02_generations/ai_videos/{sha256}.{ext}` (`ProjectMediaCategory::GeneratedVideo`) et les images générées dans `medias/<folderId>/02_generations/flow_images/{sha256}.{ext}` (`ProjectMediaCategory::FlowImages`). **Corriger le Brief §3.2 : ne jamais écrire une image IA dans `01_sources/images/`** (réservé aux sources réelles/archives).

**Protocole d'armement FIFO blindé (0 erreur de projet) :**
1. Au clic sur `🌐 Ouvrir sur <Site> (CEF)` (ou `Traiter le lot`), Rust ouvre/active l'onglet du fournisseur, récupère son `page_id: i32` et empile un bail **`ArmedAssistedLease`** dans une table/queue FIFO en mémoire + persistée (`assisted_prompt_jobs.armed_page_id`, TTL `45 min`) :
   `{ job_id, page_id, allowed_hosts[], target_project_id, folder_id, passage_id, provider_id, allowed_model, ai_role, anchor_sha256, input_sha256, armed_at_ms, expires_at_ms }`.
2. À `Event::DownloadStarted { filename, page_id, page_url, started_at_us }`, **AVANT** `project_context_at_download(project_history, ...)`, chercher le plus ancien bail non expiré correspondant à `page_id` (sinon repli hôte `page_url` si 1 seul bail matche cet hôte).
3. Si trouvé : figer `assisted_job_id: Some(job_id)` dans `DownloadReceipt` (champ `#[serde(default)]` rétrocompatible) et lier `receipt.project` à `media_import::project_context(&lease.target_project_id)` — **même si l'utilisateur travaille sur un tout autre projet dans le Studio**. Si le bail matche un `page_id` mais échoue à résoudre le projet, mettre le reçu en attente manuelle plutôt que de déposer le média dans le mauvais projet.
4. À l'import (`media_import.rs:745-760`), transmettre à `seal_browser_import_provenance()` le contexte complet `(allowed_model, ai_role, anchor_sha256, input_sha256, passage_id)` (et appeler `merge_upscale_provenance()` si `kind == VideoUpscale` pour interdire tout blanchiment de licence).
5. Dès confirmation `report.verified`:
   - Consommer le bail FIFO et passer la carte en `done` ;
   - Appeler `AiVideoQuotaStore::record_clip_usage()` ;
   - Attacher le candidat au `passage_id` dans `ScriptVisualDocument` (sous verrou de révision ; **rognage automatique `1 200 ms` en fin de clip pour `zsky`** afin de retirer `MADE WITH zsky.ai`) ;
   - Si le fournisseur est `480p` (`taaft`/`vheer`) et que le beat est marqué plein écran, créer automatiquement la carte fille `VideoUpscale` (`upsampler`) pré-remplie avec `input_media_path` + bouton `📎 Révéler le MP4 480p` ;
   - Émettre un événement WebSocket `assisted_prompts.job_completed` qui réveille l'agent et met à jour la pilule CEF vers le prompt suivant.
6. **Fallback hors CEF :** zone glisser-déposer / `Choisir un fichier…` sur chaque carte, branchée sur exactement la même fonction Rust `import_assisted_file(job_id, path)`.

### 5.4 Contrat d'entrée Agent Cloud (Gemini Web) `[C]`

- **Rejeter** l'extension de `project/<folderId>/docs/gemini_bridge/` : `google_drive/editing_bridge.rs` pèse déjà **`70,8 Ko`** et s'occupe de la synchro 3-voies par projet.
- **Recommander** un dossier racine unique **`_assisted_inbox/`** sur Google Drive, miroir exact du modèle éprouvé `vision_missions/inbox_watcher.rs` (`20,3 Ko` : API Drive v3 → repli auto Drive Desktop, double passe de stabilité, dédup SHA-256, actif uniquement à la demande / poll léger).
- **Schéma JSON unique multi-projets :** `track-content-assisted-prompts-v1` (un seul fichier `.json` peut contenir 1 à 20 cartes pour plusieurs `project_id`), soumis à l'entrée exactement au même validateur Rust `NO_RESEARCH_DELEGATION` + `EpisodeAiCaps` que les agents locaux.

---

## 6. Point 6 — Arbitrage `Google Drive auto_sync_enabled` & Finitions Lot D

### 6.1 Arbitrage `auto_sync_enabled` : **REJETER le timer 3-voies, assumer la synchro à la demande** `[C]`

- **Preuve exhaustive (`Select-String` sur `backend/desktop/src` et `frontend/desktop-ui/src`) :** aucun timer ni worker Rust ne lit `auto_sync_enabled` ou `auto_sync_interval_secs` (uniquement sérialisés dans `google_drive/types.rs:140`, `ui_bridge/drive.rs:144`, `settings.svelte.ts`, et affichés dans `SettingsDriveTab.svelte:170`). Le libellé UI dit déjà *« synchronisation projet manuelle · Actualiser maintenant »* juste au-dessus de boutons `5 min | 10 min | 15 min` totalement factices !
- **Décision recommandée : retirer la case et les boutons `5 / 10 / 15 min` de l'UI** (conserver les champs `#[serde(default)]` dans `GoogleDriveConfig` pour ne casser aucun JSON existant) et afficher honnêtement *« Synchronisation projet à la demande · Les boîtes `_vision_inbox` et `_assisted_inbox` sont surveillées automatiquement dès qu'une mission attend »*.
- **Pourquoi rejeter un timer 3-voies toutes les 5 min :** risque réel de contention SQLite (`StudioStore`), génération JPEG planche-contact coûteuse pendant un rendu vidéo, et conflits de fichiers dans `project/<folderId>/production/` pendant qu'un agent édite le projet.

### 6.2 Fichiers & correctifs exacts des 4 finitions Lot D `[C]`

| Finition | Fichiers exacts vérifiés | Cause racine & correctif minimal |
| :--- | :--- | :--- |
| **1. Barre collante & Client ID Drive** | `ui/components/screens/settings/SettingsDriveTab.svelte` (`16,9 Ko`) | `.save-bar` (`position: sticky; bottom: 0;`) reste flottante même sans modification (`hasUnsavedDriveChanges === false`) et coupe la carte *Guide `_GEMINI_INDEX.md`*. La rendre `sticky` **uniquement quand dirty** + `padding-bottom: 72px` sur `.settings-shell`. Masquer `OAuth Client ID` (`L312`) derrière `type="password"` + toggle `Afficher`. |
| **2. Planificateur actif (5 barres + minimap)** | `PlannerCanvasScreen.svelte` (`11,5 Ko`), `PlannerReviewPolicyBar.svelte` (`9,1 Ko`), `PlannerNicheForgeView.svelte` (`14,1 Ko`), `PlannerCanvasStage.svelte` (`10,1 Ko`), `styles/planner-canvas.css` (`14,3 Ko`) | **Double montage confirmé** de `PlannerReviewPolicyBar` (`PlannerCanvasScreen:101` + `PlannerNicheForgeView:101`). La replier dans un popover compact dans `.pc-hud-top`. Corriger le sélecteur mort `.pc-top` (`PlannerCanvasStage:47`), retrancher `inspectorOpen ? 356 : 0` à la largeur dans `fitAll()`, et piloter le masquage/décalage de `.pc-minimap` sur **`viewWidth >= 780`** (la `@media (max-width: 820px)` actuelle teste `window.innerWidth` au lieu du conteneur !). |
| **3. Connexions & Clés API (`12/14`, `?`, Pexels)** | `src/connections_hub/mod.rs` (`17,3 Ko`), `SettingsScreen.svelte` (`12,6 Ko`), `SettingsConnectionsTab.svelte` (`8,6 Ko`), `ConnectionServiceCard.svelte` (`12,7 Ko`) | Supprimer le `?` parasite codé en dur à **`SettingsScreen.svelte:146`** (`OAuth navigateur, clés & guides ?`). Corriger le faux décompte `12 / 14` (`connections_hub/mod.rs:150` compte `google_flow` en `configured: false` alors qu'il est `cef_session` 0 clé → afficher `12 / 13 clés + 1 CEF`), ajouter le badge honnête `API en pause · CEF prêt` sur `pexels`, ajouter le filtre `À configurer` et les micro-jauges issues de `collect_media_quotas_snapshot()`. |
| **4. Version `v0.1.0` & ménage racine** | `src/ui_bridge/handlers/shell_handlers.rs:237`, `src/agent_cli/projects.rs:272`, `backend/desktop/packaging/Invoke-WorkspaceCleanup.ps1:158-160` | Remplacer l'affichage nu `env!("CARGO_PKG_VERSION")` par `0.1.0 (<short_sha> · YYYY-MM-DD)` via un `build.rs` minimal écoutant **uniquement** `.git/HEAD` et `.git/refs/` (zéro invalidation du cache incrémental Cargo lors des éditions `.rs` !). Les 3 fichiers racine `.text-audio-cdp-diagnostic.json` (`894` o), `playback-audit-input.json` (`144` o) et `playback-audit-request.json` (`999` o) datent d'octobre 2026 et n'ont **aucune référence code/test** — suppression sûre via `Invoke-WorkspaceCleanup.ps1 -IncludeDiagnostics`. |

---

## 7. Point 7 — Budgets de Modularité & Fichiers Protégés (Gate 2) `[K]`

### 7.1 Fichiers protégés proches des plafonds (interdiction d'y loger la logique Lots A–D)

| Couche | Plafond Gate 2 | Fichier | Taille mesurée | Règle pour les Lots A–D |
| :--- | ---: | :--- | ---: | :--- |
| Rust | `200,0 Ko` | `src/dossiers.rs` | `177,9 Ko` (`182 143` o) | Hors périmètre — ne pas toucher |
| Rust | `200,0 Ko` | `src/editing_studio/text_audio.rs` | `170,1 Ko` (`174 151` o) | Hors périmètre — ne pas toucher |
| Rust | `200,0 Ko` | **`src/sites/flow_browser.rs`** | **`164,1 Ko` (`168 086` o)** | **PROTÉGÉ** — uniquement 1–2 appels de délégation vers `assisted_prompts` / `native_downloads` |
| Rust | `200,0 Ko` | `src/editing_studio/composition.rs` | `150,4 Ko` (`154 043` o) | Hors périmètre — ne pas toucher |
| Rust | `200,0 Ko` | **`src/storage/mod.rs`** | **`140,7 Ko` (`144 093` o)** | **PROTÉGÉ — 0 octet ajouté** (`CREATE TABLE IF NOT EXISTS` dans `assisted_prompts/store.rs`) |
| UI v2 | `45,0 Ko` | `StudioFrameReviewView.svelte` | `41,3 Ko` (`42 279` o) | Hors périmètre — ne pas toucher |
| UI v2 | `45,0 Ko` | `lib/studio/motionCraftLive.svelte.ts` | `39,9 Ko` (`40 888` o) | Hors périmètre — ne pas toucher |
| UI v2 | `45,0 Ko` | **`styles/shell.css`** | **`37,6 Ko` (`38 551` o)** | **PROTÉGÉ — 0 CSS ajouté** (utiliser `styles/assisted-prompts.css`) |
| UI v2 | `45,0 Ko` | `lib/studio.svelte.ts` | `36,2 Ko` (`37 022` o) | Hors périmètre — ne pas toucher |
| UI v2 | `45,0 Ko` | **`lib/types.ts`** | **`34,2 Ko` (`35 068` o)** | **PROTÉGÉ** — garder les types Lots A/C dans leurs modules dédiés |

### 7.2 Fichiers du périmètre Lots A–D (tous sous les plafonds) & 3 extractions préventives

- **Rust :** `local_chat/usage.rs` (`39,2 Ko`), `local_chat/providers.rs` (`25,5 Ko`), `local_chat/runner.rs` (`47,2 Ko`), `local_chat/store.rs` (`37,5 Ko`), `agent_registry/resolve.rs` (`14,8 Ko`), `agent_registry/catalog_cli_ai_video.rs` (`6,7 Ko`), `agent_registry/catalog_scripts.rs` (`8,6 Ko`), `editing_studio/ai_video_pool/{mod,planner,quota,provenance_store,tests}.rs` (`13,3` / `18,3` / `9,4` / `7,4` / `17,6 Ko`), `sites/flow_browser/{native_downloads,media_import,provider_provenance}.rs` (`58,7` / `86,5` / `1,5 Ko`), `google_drive/editing_bridge.rs` (`70,8 Ko` — **ne pas toucher**), `vision_missions/inbox_watcher.rs` (`20,3 Ko`), `connections_hub/mod.rs` (`17,3 Ko`).
- **UI v2 :** `GovernanceScreen.svelte` (`8,1 Ko`), `VisionMissionQueuePanel.svelte` (`16,7 Ko`), `SettingsDriveTab.svelte` (`16,9 Ko`), `SettingsScreen.svelte` (`12,6 Ko`), `SettingsConnectionsTab.svelte` (`8,6 Ko`), `ConnectionServiceCard.svelte` (`12,7 Ko`), `ChatQuotaPopover.svelte` (`11,4 Ko`), `LocalAgentSubscriptionsCard.svelte` (`8,0 Ko`), `PlannerCanvasScreen.svelte` (`11,5 Ko`), `PlannerReviewPolicyBar.svelte` (`9,1 Ko`), `PlannerNicheForgeView.svelte` (`14,1 Ko`), `PlannerCanvasStage.svelte` (`10,1 Ko`), `styles/planner-canvas.css` (`14,3 Ko`).

**3 extractions préventives recommandées avant/pendant l'implémentation :**
1. **Lot A :** extraire `src/local_chat/usage_probes.rs` depuis `local_chat/usage.rs` (`39,2 Ko`) pour isoler les sondes `agy 1.6.5` (async single-flight), `Claude OAuth` (`expiresAt` + `meter`/`limits[]`) et `Codex JSONL`.
2. **Lot C :** créer des fichiers 100 % isolés (`src/assisted_prompts/{mod.rs, store.rs, router.rs, drive_inbox.rs}`, `ui/components/assisted/{AssistedPromptQueuePanel, AssistedPromptCard}.svelte`, `ui/lib/assistedPrompts.svelte.ts`, `ui/styles/assisted-prompts.css`).
3. **Lot C :** factoriser un petit helper Drive (`InboxStabilityTracker` + fallback `API v3 → DesktopFolder`) partagé entre `vision_missions/inbox_watcher.rs` et `assisted_prompts/drive_inbox.rs`, sans toucher à `google_drive/editing_bridge.rs` (`70,8 Ko`).

---

## 8. Tableau Décisionnel Final & Conseils Francs Terrain

### 8.1 Tableau de synthèse décisionnelle

| Brique | Verdict | Lot | Risque / Preuve | Conseil concret |
| :--- | :---: | :---: | :--- | :--- |
| Détection `Antigravity 1.6.5` (`%LOCALAPPDATA%\agy\bin\agy.exe`) | **À ajuster** | **A** | `[B][E]` `agy.exe 1.6.5` présent mais pas dans `.gemini\bin`, **sans `agy.version.json`** | Élire le binaire par `mtime` le plus récent et cacher `(version, mtime_ms)` dans `chat_provider_cache`. |
| Détection `Codex 0.180.0` *(découverte locale)* | **À ajuster** | **A** | `[B][C][E]` `0.104.0` (pnpm) cassé sur `effort="max"` ; `0.180.0` natif déjà installé | Inclure `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe` dans la même élection par `mtime`. |
| Sonde `agy 1.6.5 usage --json` | **À ajuster** | **A** | `[E][R]` **`17 606 ms`** (serveur inactif), `snake_case`, `remaining_fraction`, pas de champ `plan` | Exécution **asynchrone *single-flight*** (timeout 25 s, TTL 10 min) + `EventHub`, `model_groups_json` en SQLite local. |
| Fix bug `v <= 1.0 → * 100` (`usage.rs:245`) | **Feu vert** | **A** | `[C][E]` Corrompt toute valeur `]0.0, 1.0]` (`0.8 % → 80 %`, `1.0 % → 100 %`) | Séparer `parse_percent_0_100` et `parse_remaining_fraction_0_1` ; zéro heuristique d'échelle. |
| Sonde Claude OAuth + garde `429/401` | **À ajuster** | **A** | `[C][E]` `HTTP 200` (`1 973 ms`) ; risque de bloquer `suggest_fallback_target()` si `resets_at_ms <= now` | Pré-check `expiresAt` local, `User-Agent` dynamique, exploiter `meter`/`limits[]`, purger toute fenêtre expirée (`resets_at_ms <= now`). |
| Refonte barres `%` + `modelGroups[]` + `ai_video_pool` dans Quotas | **Feu vert** | **A** | `[C]` `ai_video_pool::quota::quick_pool_status()` prêt (< 1 ms) | Aligner `ChatQuotaPopover` & `LocalAgentSubscriptionsCard` sur la clarté terminal ; remonter `Activer % serveur` sur la carte Claude. |
| Préambule compact `runner.rs` + bloc Mode Conseil | **À ajuster** | **B** | `[C]` `runner.rs:373` tronque le JSON brut à `1 200` car. | Injecter préambule Studio (~450 o) + bloc structuré lecture seule (~350 o) avec résumé quotas et chemins `.agents/skills/tc-domain-*/SKILL.md`. |
| `Surface::Script` dans `agent_registry/resolve.rs` | **À ajuster** | **B** | `[C]` Scripts HTTP absents de `catalog_scripts.rs` ; risque test `resolve.rs:365` | Enregistrer les 4 scripts + mots-clés FR/EN, exposer un champ `"scripts"` séparé (max 2) rogné en premier par `fit()`. |
| Repli `b_roll_insert → taaft` + `needsUpscale` + `vidou` blacklist | **À ajuster** | **B** | `[C][R]` `upsampler` (`3/j`) fuit dans `recommend_provider()` (`quota.rs:241`) | Exclure `tier == "utility_upscaler"` de la génération primaire ; repli `TextToVideo` uniquement pour `BRollInsert` quand `720p+` I2V indisponible ou sans ancre. |
| Ticket `software_gap` Agnes AI Free API | **Feu vert** | **B** | `[R]` Reste à vérifier clé + séparation juridique `pavo-ai.work` | Enregistrer en `Capability Lab`, aucune intégration code tant que non vérifié. |
| Hygiène scripts HTTP 2026 + `capture-web-proof` CEF | **Feu vert** | **B** | `[C]` 0 dépendance Google CSE ; UA Wikimedia + backoff `Retry-After` à durcir | Corriger `UA` / backoff `media-archive-search.mjs` & `openverse-image-search.mjs`, ajouter `capture-web-proof`, mettre à jour la **source Rust** de `web_media_research_router` puis `sync-agent-standard`. |
| Module `src/assisted_prompts/` (`NO_RESEARCH_DELEGATION`) | **Feu vert** | **C** | `[C][K]` 0 octet dans `storage/mod.rs` (`140,7 Ko`) ; non bloquant | Enum fermé Rust `AssistedJobKind` + validation liste blanche + `EpisodeAiCaps`. |
| 5ᵉ onglet `Prompts Assistés` dans `GovernanceScreen.svelte` | **Feu vert** | **C** | `[C][K]` `GovernanceScreen.svelte` ne pèse que `8,1 Ko` | Portée `Tous les projets`, groupement par site, bandeau `StudioVisualsView`, **pilule armée dans la barre CEF**. |
| Auto-routage `native_downloads.rs` vers bon projet | **À ajuster** | **C** | `[C]` `project_history` lie au projet actif Studio ; images IA vont en `02_generations/flow_images/` (pas `01_sources/`) | **File FIFO de baux armés par `(page_id, allowed_hosts)`** prioritaire sur `project_history` ; scellage `MediaProvenanceV1` complet + rognage auto `1 200 ms` `zsky` + carte fille `upsampler`. |
| Boîte d'entrée Agent Cloud (Gemini Web) | **À ajuster** | **C** | `[C][K]` `editing_bridge.rs` pèse déjà `70,8 Ko` | Utiliser un dossier racine unique **`_assisted_inbox/`** (modèle `vision_missions/inbox_watcher.rs`), pas `docs/gemini_bridge/` par projet. |
| Timer arrière-plan `Google Drive auto_sync_enabled` | **À rejeter** | **D** | `[C]` Aucun timer Rust existant ; risque contention SQLite / conflits agents | Retirer la case et les boutons `5/10/15 min` (garder champs `#[serde(default)]`) et assumer la synchro projet à la demande + veille `_vision_inbox`/`_assisted_inbox`. |
| Finitions `SettingsDriveTab`, `Planner`, `Connexions`, `v0.1.0`, ménage | **À ajuster** | **D** | `[C]` Double montage `PlannerReviewPolicyBar` ; `.pc-top` mort ; `?` en dur `SettingsScreen:146` ; `google_flow` compté manquant | Appliquer les correctifs ciblés §6.2 + `build.rs` scoped `.git/HEAD` + `Invoke-WorkspaceCleanup.ps1 -IncludeDiagnostics`. |

### 8.2 Quatre idées terrain supplémentaires pour fluidifier la triade *Agent Local + Agent Cloud + Humain*

1. **File FIFO d'armement par onglet CEF + bouton `📋 Copier & Ouvrir suivant` :** lorsqu'il y a 4 prompts `LoreMotion` ou `TAAFT` issus de 2 projets différents, l'humain ouvre **un seul onglet**, clique `Coller → Générer → Télécharger` 4 fois d'affilée, et chaque téléchargement part automatiquement dans le bon projet et le bon `passage_id` pendant que la pilule CEF arme la carte suivante toute seule.
2. **Pré-contrôle local `expiresAt` OAuth Claude + élection par `mtime` des binaires CLI (`agy 1.6.5` & `codex 0.180.0`) :** supprime définitivement les pannes silencieuses dues aux mises à jour Windows dans de nouveaux dossiers (`%LOCALAPPDATA%\agy\bin`, `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`) et les appels HTTP `401` inutiles.
3. **Rognage automatique `source_out_us` (`-1 200 ms`) sur `ZSky` + chaînage auto `480p → Upsampler` :** rend techniquement impossible qu'un carton `MADE WITH zsky.ai` ou qu'un plan `480p` plein écran oublié atteigne la timeline finale.
4. **Commande CLI `assisted-prompts enqueue` / `status` strictement non bloquante :** l'agent enfile ses cartes génératives en `< 50 ms`, poursuit immédiatement Voix + LiveScene + Archives/B-roll HTTP, et ne consomme les clips auto-liés aux `passage_id` qu'à la phase d'assemblage final — zéro temps mort, zéro token brûlé à attendre des files d'attente web.
