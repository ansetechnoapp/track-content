# Avis Local — Cockpit Multi-Plateformes, Fusion Studio <-> CEF & Couche Petit Agent

- **Date :** 2026-12-26 | **Mode :** lecture seule stricte (contre-analyse indépendante, zéro build/test/commit)
- **Base :** `main` post-B0..B4 (`PROTOCOL_VERSION = 11`), `LOT-FREE4` (`connections_hub`) et `LOT-FREE5`
- **Inspecté :** `browser-runtime/src/`, `src/ui_v2/`, `src/sites/`, `src/workspace_hub/`, `src/channel_plan/`, `src/connections_hub/`, `src/creators_radar/`, `src/google_drive/oauth.rs`, `src/niche_forge/`, `src/browser_agent_cli.rs`, `src/agent_cli/`, `resources/ui-v2/src/`.

## 0. Verdict global franc (Accord / Désaccord avec le Cloud)

**Accord sur les 4 fondations, désaccord franc sur 8 hypothèses techniques et l'ordre des lots.** Le Cloud a raison sur : le socle hybride `tao + wry/WebView2 + CEF isolé`, l'analytique `API/CSV d'abord -> SQLite` (CEF chirurgical seulement), la réutilisation de `workspace_channels` + `channel_plan_pillars` (sans table `NichePillar`), et la hiérarchie agent `JSON L1 < 400 tokens -> DOM/CSV -> capture-target`. En revanche, le code réel post-B0..B4 contredit plusieurs hypothèses Win32/CEF/OAuth/UI v2 et révèle **3 bogues d'intrusion Agent -> Humain**.

| Sujet | Avis | Écart prouvé par le code |
| :--- | :--- | :--- |
| Gel `rAF` WebGL2 hors Studio | **Désaccord** | `App.svelte` démonte le Studio et `dispose()` WebGL2 sur `browser` ; seule `playbackRaf` continue. |
| LRU 1–2 `RequestContext` en RAM | **Désaccord** | Impossible sous CEF M154 (`ProfileManager`). Le vrai défaut est l'init **eager** des 32 contextes au boot. |
| `DeferWindowPos` sur `WorkPanel` | **À rejeter** | API Win32 inopérante entre PID distincts. Geler le slot CEF pendant le drag. |
| EcoQoS / `BELOW_NORMAL` sur CEF | **À rejeter** | Risque IPC/audio en `dock` sans mesure sur machine sans GPU dédié (`memory/agents/07`). |
| `platform = "multi"` | **À rejeter** | 1 chaîne = 1 plateforme, 1 format (`16:9` / `9:16`), 1 identité externe. |
| OAuth YT Analytics / Reporting v1 | **À ajuster** | Keyring scopé `account_id` (collision) ; Reporting v1 = 24–48 h ; *Testing* = révocation 7 j. |
| CSV TikTok Studio (3 voies) | **À ajuster** | Pas de courbe 61 pts ni hold 2–3 s dans le CSV global ; `human_verification.rs` ignore TikTok. |
| Étendre `--compact agent context` | **Désaccord** | Lance `ScriptBridge` et est figé par schéma. Créer `analytics pulse`. |

**8 constats critiques sur disque :**
1. **WebGL2 déjà libéré :** `PreviewCanvasLayers.svelte` redessine via `$effect` (zéro boucle `rAF` permanente) et détruit 5 FBO RGBA8/textures/shaders/VAO via `webgl2Compositor.ts:456-474`. `StudioPreviewStage.svelte` appelle `audioEngine.stopAll()` au démontage ; seule `StudioPlaybackController.playbackRaf` (`studioPlayback.ts:52`) tourne encore si `studio.playing` était vrai.
2. **Init eager `SessionContexts` :** `ProcessHandler::on_context_initialized` (`host.rs`) enregistre les 32 sessions dès le boot alors que `create_browser_internal` appelle déjà `ensure_request_context`. Retirer une entrée de `SessionContexts.contexts` (`session_contexts.rs:15`) ne détruit pas le `Profile*` Chromium avant `cef::shutdown()`.
3. **Drag `WorkPanel` :** `browser.svelte.ts:169-220` coalesce déjà `syncViewport` (`rAF` + `viewportInFlight`). La saccade vient du déphasage entre `SetWindowRgn` (PID hôte, `ui_v2/mod.rs`) et `SetWindowPos` (PID CEF, `native_viewport.rs`).
4. **3 intrusions Agent -> Humain :** (a) `BrowserNavigateInSession` (`media_helpers.rs:2017-2047`) appelle `switch_mode(true)` si le mode manuel tourne (tue et relance Chromium) ; (b) `OpenUrlInSession` (`host.rs`) force `select_new = true` et vole `active_page_id` ; (c) `browser_agent_cli.rs` apparie les cibles CDP via `target_matches_host` toutes sessions confondues et n'accepte pas `--session` sur `capture-target`/`screenshot`/`eval`.
5. **Couplage JSON/SQLite & regex :** `browser-sessions.json` (`browser_sessions.rs:6,20`, `SCHEMA_VERSION = 1`, `deny_unknown_fields`) exclut toute `FOREIGN KEY`. `workspace_hub/validation.rs:166-205` n'accepte que 6 regex codées en dur (`matches_pattern`).
6. **Blocages format court :** `channel_plan` refuse `< 30 s` (`store_items.rs`, défaut `600 s` ; `create_item_from_video` borne `60..=3600`) et `target_slot_sec < 45` (`channel_plan/mod.rs:122-128`, modes `adsense_*`).
7. **Keyring OAuth global :** `youtube-oauth:{account_id}` (`keyring_store.rs:16`, `connections_hub/mod.rs`) écrase le jeton en multi-chaînes.
8. **Zones rouges taille (`Invoke-MaintenanceGate.ps1:165-171`) :** Gate 2 ignore `browser-runtime/`, où `host.rs` atteint **156 753 o** ; côté `src/`, `flow_browser.rs` = **139 801 o**, `media_helpers.rs` = **100 463 o**, `agent_cli/mod.rs` = **76 646 o**, `StudioPreviewStage.svelte` = **34 735 o**, `shell.css` = **38 551 o** (plafond 45 Kio).

## 1. Fusion « 1 seule app » & Performances Studio <-> CEF (post-B0..B4)

### 1.1 Thème sombre Chromium & suppression du flash blanc
`cef = "=154.5.0"` (`browser-runtime/Cargo.toml:14`) expose `ImplRequestContext::set_chrome_color_scheme(variant: ColorVariant, user_color: u32)` avec `ColorVariant::{SYSTEM, LIGHT, DARK}`. Cet appel bascule **à chaud sans relancer CEF** l'omnibox, la barre de favoris, les menus natifs, `chrome://bookmarks` et `prefers-color-scheme`, sans activer `WebContentsForceDark` (qui altérerait YouTube/Flow). L'appliquer dans `SessionContexts::register` (`session_contexts.rs:21`) et via `Command::SetAppearance`.

Pour supprimer le flash clair (notamment sur `about:blank` / `Ctrl+T` ou après `FIRST_LOAD_PRESENTATION_GRACE = 1 200 ms`, `host.rs:30`) :
1. Passer `Settings.background_color` et `BrowserSettings.background_color` (`host.rs`) à `0xFF0C0D10` (`--bg-app` sombre, `tokens.css:10`) ou `0xFFEAEDF2` (`--bg-app` clair, `tokens.css:93`).
2. Dans `native_viewport.rs:31` et `host_cef_slot.rs:122`, remplacer `if msg == WM_ERASEBKGND { return 1; }` par un `FillRect` GDI uni sur `--bg-app` (`Win32_Graphics_Gdi` déjà actif dans `browser-runtime/Cargo.toml:17`).
3. Corriger `initial_theme_from_db()` (`ui_v2/mod.rs:28-39`) : `"auto"` force aujourd'hui `(12,13,16,255)` au lieu de suivre Windows (`ColorVariant::SYSTEM`, aligné sur `state.svelte.ts:483`).

**Protocole :** montée `PROTOCOL_VERSION = 11 -> 12` **requise** (`deny_unknown_fields` sur `Config`/`Command`/`Event` dans `protocol.rs:104,404,510`, contrôle strict `host.rs:231`).

### 1.2 Relais clavier `OnPreKeyEvent` & focus handoff Win32
Éviter de grossir `host.rs` (`156 753 o`) : créer `browser-runtime/src/keyboard_relay.rs` (ou étendre `native_commands.rs`, `8 594 o`) via `wrap_keyboard_handler!` (`on_pre_key_event` fournit `focus_on_editable_field`, `modifiers`, `windows_key_code`, `type_`) et exposer `keyboard_handler` sur `BrowserClient`.

`App.svelte` ne définit que `Ctrl+K`, `Ctrl+J` (masqué sur `browser`), `Ctrl+Maj+B` et `Ctrl+Maj+1..5` : **aucun raccourci n'existe encore pour « Retour Studio » ou « Toggle rail ».** Garde-fous requis :
- **AZERTY / `AltGr` :** ignorer `EVENTFLAG_CONTROL_DOWN | EVENTFLAG_ALT_DOWN` (préserve `{ [ | @ ] } ~ #`).
- **Champs éditables :** relayer `Ctrl+K` (`return 1` sur `KEYEVENT_RAWKEYDOWN`) **seulement si `focus_on_editable_field == 0`** (conserve l'insertion de liens dans YouTube Studio/Docs ; évite `IDC_FOCUS_SEARCH` ailleurs).
- **Alignement `App.svelte` + `keyboard_relay.rs` :** ajouter `Ctrl+Maj+E` (ou `Alt+Maj+S`) pour `app.toggleBrowser()` ; sur `browser`, router `Ctrl+Maj+B` vers `browser.toggleRail()` (neutralise `IDC_SHOW_BOOKMARK_BAR`, déjà géré par `native_chrome.rs:101`). Laisser `Ctrl+T/W/Tab/1..9` à `native_commands.rs` (B3) et `Ctrl+C/V/X/Z/Y/A/F/L/R` à Chromium.
- **Focus Handoff Win32 :** à réception de `Event::ShellShortcut`, `ui_v2/mod.rs` doit redonner explicitement le focus au HWND WebView2 avant de pousser l'événement à Svelte.

### 1.3 Perf, RAM & drag `WorkPanel`
- Ajouter `studio.pause()` dans `AppState.openScreen('browser')` (`state.svelte.ts:505`) ; ne jamais geler WebGL2 en `dock`.
- Supprimer la boucle eager dans `on_context_initialized` (`host.rs`) au profit du lazy init (`ensure_request_context`).
- Rendre `TabSuspender.max_live_tabs` dynamique (`tab_suspender.rs:8` : `6` plein écran, `2` en `dock` / lecture / export) ; garder `CefIdleReaper` (`180 s` / `15 s` contrôlé, `cef_idle_reaper.rs:6,295`), abaissé à `30 s` pendant un export FFmpeg si CEF est caché.
- Sur `WorkPanel.svelte:88-117`, geler/masquer temporairement le slot CEF entre `pointerdown` et `pointerup` (placeholder `--bg-app`), puis commiter un seul `Bounds` à la relâche.

## 2. Modèle Multi-Plateformes (YouTube + futur TikTok), Liaison Session CEF & Multi-Niches

### 2.1 Liaison `ChannelRecord.cef_session_id`
Conserver `browser-sessions.json` (`browser_sessions.rs`, `SCHEMA_VERSION = 1`, `MAX_SESSIONS = 32`) et ajouter `cef_session_id TEXT` nullable (validé par `protocol::valid_session_id`) à `workspace_channels` (`store_channels.rs`, `ChannelRecord` dans `workspace_hub/mod.rs:97-112`).

- **Renommage / Suppression :** UUID invariant au renommage. À `BrowserUiCommand::SessionDelete` (`media_helpers.rs:1940`), lancer `UPDATE workspace_channels SET cef_session_id = NULL WHERE cef_session_id = ?1`, plus une guérison douce en lecture : UUID absent du catalogue => `None`, **jamais de repli silencieux sur `"default"`** (anti-mélange de cookies, `session_contexts.rs:120`).
- **Switch depuis `Titlebar.svelte` :** ne jamais démarrer CEF à froid (`memory/agents/07`) ni interrompre `tabsLocked`. Adapter le 4e raccourci `ESSENTIALS` (`NavigatorRail.svelte:16-21`) : `YouTube Studio` ou `TikTok Studio` selon `channel.platform`.

### 2.2 Préparer TikTok sans sur-architecturer YouTube
- **Rejeter `"multi"` :** `platform TEXT NOT NULL DEFAULT 'youtube'` borné à `["youtube", "tiktok"]`, plus `external_channel_id` et `external_handle`. Une marque YT 16:9 + TikTok 9:16 = **2 `ChannelRecord`**.
- **Schéma JSON :** `schemas/workspace-channel-request.v1.schema.json` a `additionalProperties: false` et `anyOf`, et `validation.rs:166-205` ne connaît que 6 regex dans `matches_pattern`. Déclarer `camelCase` + `snake_case` dans `properties`/`anyOf` et valider les formats en Rust.
- **Format court `9:16` :** déjà accepté dans `workspace_hub` (`validation.rs:387-395`), mais `channel_plan` doit abaisser `target_duration_sec` min de `30 s` à `10 s` (défaut = `channel.dna.target_duration_sec`, `store_items.rs`) et assouplir `target_slot_sec >= 45` si `target_duration_sec < 90` (`channel_plan/mod.rs:82-86,122-128`, ajout `platform_native` / `affiliate_only`).

### 2.3 Multi-niches & Audience Drift Guard
Réutiliser `channel_plan_pillars` (`MAX_PILLARS_PER_CHANNEL = 12`, `channel_plan/mod.rs:65-80`). Deux ajouts ciblés suffisent :
- `default_style_variation_id` sur `channel_plan_pillars` (hérité par `channel_plan_items.style_variation_id`, déjà présent dans `store_items.rs`).
- `(published_external_id, published_url, published_at_ms)` sur `channel_plan_items`.
- **Plancher statistique Drift Guard :** ne déclencher `< 5 abonnés / 1K vues` (sur 3–5 vidéos) qu'à partir de `>= 1 000 impressions` YT ou `>= 500 vues` TikTok et âge `>= 72 h`.

## 3. Faisabilité OAuth YouTube Analytics/Reporting (multi-comptes, Testing mode, Keyring)

- **Multi-chaînes sans casser FREE-4 :** `youtube-oauth:{account_id}` (`keyring_store.rs:16`, `connections_hub/mod.rs`, client Google issu de `google_drive/oauth.rs:16`) ne supporte qu'un seul Brand Account par espace. Le laisser intact pour `creators_radar` et ajouter **`youtube-channel-oauth:{channel_id}`** sous `TrackContentDesktop`. Après PKCE, appeler `channels.list?part=snippet&mine=true` (1 unité) pour vérifier/remplir `external_channel_id` (`UC...`) et `external_handle`. Ajouter aussi « Ouvrir/Copier le lien OAuth dans la session CEF de cette chaîne » en complément d'`open_in_system_browser` (`oauth_flows.rs`).
- **Analytics v2 vs Reporting v1 :** demander `youtube.readonly` + `yt-analytics.readonly` (sans `yt-analytics-monetary.readonly` pour l'instant). *Analytics API v2* (`reports.query`) est synchrone (`audienceWatchRatio` 100 pts, `relativeRetentionPerformance`, AVD, APV, abonnés, sources). *Reporting API v1* (`channel_reach_basic_a1`, impressions/CTR) exige une **3e API GCP**, un `jobs.create` et **24–48 h** d'attente sans rétroactivité : la reporter en C2b.
- **Piège *Testing* mode (7 jours) :** Google révoque les `refresh_token` après 7 jours (`invalid_grant`, limite 100 testeurs). Documenter dans `connections_hub/guides.rs` le passage gratuit en *In Production* (usage propriétaire seul ; isoler un client/projet GCP YouTube dédié si le projet actuel porte déjà le scope restreint `drive` de `google_drive/oauth.rs:25`), et gérer un état `reauth_required` non destructif dans le pulse L1.

## 4. Stratégie TikTok (Analytique CSV/CEF + Veille créateurs future)

Écarter la *TikTok Business API* en prérequis J1 est justifié (domaine HTTPS + validation entreprise hors budget zéro, `memory/agents/02`). La stratégie `CSV Studio + CEF lecture seule + trait ChannelAnalyticsProvider` tient, sous **3 corrections** :
1. **CSV global incomplet :** *Overview/Content* donne séries quotidiennes, totaux, médiane 7j des 15–20 derniers posts et `shares_per_1k`, mais **ni courbe 61 pts, ni hold 2–3 s, ni `completion_rate_pct`**. Prévoir une ingestion à 2 niveaux (CSV global + import/lecture ponctuelle par vidéo ciblée).
2. **Localisation CSV :** gérer BOM UTF-8, `,`/`;`, en-têtes FR/EN et dates localisées. Pas de dépendance XLSX tant qu'un export réel ne l'exige pas.
3. **Anti-bot TikTok dans `human_verification.rs` :** lines `18-42` ne détectent que `accounts.google.com` et Cloudflare. Ajouter `TikTokLogin` (`/login`) et `TikTokSecurityChallenge` (`secsdk-captcha` / slider) pour rendre immédiatement la main à l'humain.

**Veille créateurs future (`creators_radar`) :** `store.rs` (`UNIQUE(channel_id, youtube_channel_id)`) et `youtube.rs:106-113` (`UC` 24 car., vidéo 11 car.) sont figés YouTube. Zéro polling CEF en boucle sur 20 comptes : reporter la migration `(platform, external_creator_id)` en C2b avec `https://www.tiktok.com/oembed?url=...` (sans clé) + bouton humain 1-clic « Épingler dans Creators Radar ».

## 5. Surimpression Rétention Timeline & Couche Petit Agent (L1 + Recettes CEF)

### 5.1 Ruban rétention `<TimelineCanvasSurface>`
Marges vérifiées (< 45 Kio) : `TimelineCanvasSurface.svelte` (**10 210 o**), `timelineCanvasRenderer.ts` (**17 428 o**), `TimelineTracksArea.svelte` (**10 820 o**), `UnifiedTimelineToolbar.svelte` (**14 242 o**).
- Créer `timelineRetentionOverlay.ts` (< 3 Ko) : ruban optionnel épinglé en haut (`0..52 px`, indépendant de `scrollTopPx` pour ne pas brouiller `drawClip` ligne 127), aligné via `usToX(tUs, pixelsPerSecond) - scrollLeftPx`, chutes `> 8 pts / 5 %` en `--error` (`#ff7e7e`).
- **Garde-fou temporel :** projeter sur `published_duration_us` (pas `comp.duration_us()`), avec alerte si écart `> 1,5 s`, et croiser avec l'audit prédictif existant `editing-studio retention audit` (`supervision.rs:110`).

### 5.2 Index L1 `< 400 tokens`, Recettes & Isolation CEF
**Ne pas étendre `--compact agent context`** (`agent_cli/projects.rs:141,353` démarre `ScriptBridge` et est verrouillé par `schemas/agent-context.v1.schema.json`). Créer `src/agent_cli/analytics.rs` + `src/agent_registry/catalog_cli_analytics.rs` (1 ligne de routage dans `agent_cli/mod.rs`, `76 646 o`) :
- `analytics pulse [--channel <id>]` — SQLite pur (`< 15 ms`, `< 1 400 o` / `< 350 tokens`).
- `analytics post-mortem <id>` — jointure Rust entre les 3 plus fortes chutes de rétention et les `clip_id` de `Composition` (économise ~3 000 tokens au Stratège).
- `analytics probe --recipe <yt_realtime_h6|yt_thumbnail_ab|tiktok_studio_overview|tiktok_studio_export_assist> --channel <id>` — Agent Sonde.

**Garantie anti-perturbation de l'onglet humain :** (1) ajouter `background: bool` sur `OpenUrlInSession` (`protocol.rs:424`, `select_new = !background`), (2) indexer CDP par `(page_id, session_id)` via `Event::PageTarget` (`host.rs:607`) et ajouter `--session` dans `browser_agent_cli.rs` sans fallback `target_matches_host`, (3) fail-closed sans `switch_mode(true)` si `tabsLocked`, porte `human_verification` ou session manuelle active.

## 6. Plan recommandé, impact PROTOCOL_VERSION & Tableau décisionnel final

Regrouper **tous** les changements IPC CEF dans **C1** (y compris `OpenUrlInSession { background }` pour C3) => **une seule recompilation `browser-runtime`**. Scinder C2 en **`C2a`** (P0, incluant déjà le pulse L1 SQLite) et **`C2b`** (différé).

> **Impact `PROTOCOL_VERSION` (11 -> 12) :** `protocol.rs` ajoute `Config.appearance`, `Command::SetAppearance`, `Command::OpenUrlInSession { background: bool }` et `Event::ShellShortcut { shortcut }`. Gardes à aligner : `browser-runtime/src/protocol.rs:17,274`, `packaging/Build-DesktopPackage.ps1:95`, `src/sites/flow_browser/embed.rs:1823`, `src/editing_studio/native_export/engine_tests.rs:27` (`build.mjs:17` et `Build-AgentUpdate.mjs:51` lisent `protocol.rs`).

| Brique | Décision | Lot | Taille | Proto v12 | Fichiers clés / Motif |
| :--- | :--- | :---: | :---: | :---: | :--- |
| Thème sombre CEF + fond `--bg-app` | **Feu vert maintenant** | C1 | M | Oui | `session_contexts.rs`, `native_viewport.rs:31`, `host_cef_slot.rs:122`, `ui_v2/mod.rs:28`. |
| Relais `OnPreKeyEvent` + Focus Handoff | **Feu vert maintenant** | C1 | M | Oui | Garde-fous AZERTY/`focus_on_editable_field`, `keyboard_relay.rs`, `App.svelte`. |
| `OpenUrlInSession { background }` | **Feu vert maintenant** | C1 | S | Oui | Empêche le vol d'onglet en C3 (`protocol.rs:424`, `host.rs`). |
| `studio.pause()` + lazy init `SessionContexts` | **Feu vert maintenant** | C1 | S | Non | `state.svelte.ts:505`, `host.rs` (vrais gains immédiats). |
| Gel slot CEF au drag `WorkPanel` | **Feu vert maintenant** | C1 | S | Non | `WorkPanel.svelte:88-117` (placeholder `--bg-app`). |
| `TabSuspender` dynamique (`6` écran / `2` dock) | **À ajuster** | C1 | S | Non | `tab_suspender.rs:8` (+ `CefIdleReaper` `30 s` en export). |
| `ChannelRecord.cef_session_id` + `platform` | **Feu vert maintenant** | C1 | M | Non | `NULL` à la suppression, zéro repli `"default"` ; `workspace_hub/`, `media_helpers.rs:1940`. |
| Format court `channel_plan` (`>= 10 s`) | **Feu vert maintenant** | C1 | S | Non | `channel_plan/mod.rs:122`, `store_items.rs`. |
| OAuth YouTube par chaîne (`youtube-channel-oauth`) | **Feu vert maintenant** | C2a | M | Non | Check `mine=true`, guide *In Production* ; `keyring_store.rs:16`, `oauth_flows.rs`. |
| Adaptateur YouTube Analytics v2 + SQLite | **Feu vert maintenant** | C2a | L | Non | Courbe 100 pts synchrone, `published_external_id`. |
| `default_style_variation_id` + Drift Guard | **À ajuster** | C2a | S | Non | Plancher `>= 1K impr. / 500 vues, >= 72 h` ; `channel_plan_pillars`. |
| Ruban rétention `<TimelineCanvasSurface>` | **Feu vert maintenant** | C2a | M | Non | `timelineRetentionOverlay.ts` (`0..52 px`, `published_duration_us`). |
| `analytics pulse` + `post-mortem` Rust | **Feu vert maintenant** | C2a | M | Non | Avancé dès C2a ; `agent_cli/analytics.rs`, sans toucher `agent context`. |
| Isolation CDP `(session_id, target_id)` + TikTok gate | **Feu vert maintenant** | C3 | M | Non | `browser_agent_cli.rs`, `human_verification.rs:18`. |
| CSV TikTok Studio (2 niveaux) + 4 recettes Sonde | **À ajuster** | C3 | M | Non | CSV global + lecture ponctuelle par vidéo (61 pts / hold 2–3 s). |
| YouTube Reporting API v1 (jobs 24–48 h) | **À reporter** | C2b | M | Non | 3e API GCP, latence 24–48 h, non bloquant pour v2. |
| `creators_radar` TikTok (`oEmbed` + épingle 1-clic) | **À reporter** | C2b | M | Non | `store.rs` et `youtube.rs` figés YouTube. |
| `platform = "multi"` | **À rejeter** | — | — | — | Casse format (`16:9`/`9:16`), KPIs et sessions CEF. |
| LRU RAM `CefRequestContext` | **À rejeter** | — | — | — | Retenu par `ProfileManager` CEF M154 avant shutdown. |
| `DeferWindowPos` cross-process | **À rejeter** | — | — | — | Inopérant entre PID hôte et PID CEF. |
| EcoQoS / `BELOW_NORMAL` sur CEF | **À rejeter** | — | — | — | Risque IPC/audio non mesuré sans GPU dédié. |
| Scraping / polling CEF en boucle | **À rejeter** | — | — | — | Fragile au DOM, lourd en RAM, risque anti-bot. |

**2 anti-priorités :** (1) **Zéro polling/scraping CEF automatisé** (métriques ou veille TikTok) et **zéro dépendance J1 à la TikTok Business API** ; (2) **Zéro optimisation spéculative contraire aux invariants Win32 / CEF M154** (LRU `RequestContext`, `DeferWindowPos` cross-process, EcoQoS sur CEF).
