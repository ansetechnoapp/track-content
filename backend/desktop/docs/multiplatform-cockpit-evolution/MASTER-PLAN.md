# Plan Directeur — Cockpit Analytique Multi-Plateformes (YouTube + TikTok) & Fusion « 1 Seule App » Studio <-> CEF (Lots C1 → C2b)

- **Date :** 2026-12-26
- **Accord Cloud + Agent Local :** validé après contre-analyse sur disque (`MULTIPLATFORM-COCKPIT-BROWSER-CLOUD-BRIEF.md` + `MULTIPLATFORM-COCKPIT-BROWSER-LOCAL-OPINION.md`).
- **Socle de départ :** `main` post-B0..B4 (`PROTOCOL_VERSION = 11`), `LOT-FREE4` (`connections_hub`) et `LOT-FREE5`.

## 1. Décisions d'Architecture Verrouillées
1. **Une seule montée `PROTOCOL_VERSION = 11 -> 12` (Lot C1) :** regroupe `Config.appearance`, `Command::SetAppearance`, `Command::OpenUrlInSession { background: bool }` et `Event::ShellShortcut { shortcut }` dans une unique recompilation de `browser-runtime`.
2. **Fusion « 1 Seule App » & Performances réelles :** thème sombre Chromium à chaud (`set_chrome_color_scheme`) + fond `--bg-app` (`WM_ERASEBKGND FillRect`), relais clavier `keyboard_relay.rs` (garde-fou AZERTY/AltGr + `focus_on_editable_field`), suppression de l'init *eager* des 32 `SessionContexts`, `studio.pause()` à l'ouverture de `browser`, `TabSuspender` dynamique (`6` écran / `2` dock-lecture-export), `CefIdleReaper` abaissé à `30 s` en export, gel temporaire du slot CEF au drag `WorkPanel`.
3. **1 chaîne = 1 plateforme (`youtube | tiktok`), jamais `"multi"` :** `ChannelRecord` porte `platform`, `cef_session_id` (mis à `NULL` à la suppression, zéro repli sur `"default"`), `external_channel_id` et `external_handle`.
4. **Voie principale analytique sans scraping CEF (0 Mo CEF, 0 risque anti-bot) :** YouTube Analytics API v2 + Reporting API v1 (C2b) avec OAuth isolé par chaîne (`youtube-channel-oauth:{channel_id}`), et import natif Rust CSV TikTok Studio à 2 niveaux.
5. **Couche Petit Agent Low-Context :** CLI dédiée `analytics pulse` (`< 350 tokens`, SQLite pur), `analytics post-mortem <id>` (chutes rétention jointes aux `clip_id`), et 4 recettes Sonde fail-closed (`analytics probe`) avec isolation CDP `(page_id, session_id)` et portes anti-bot TikTok.
6. **Rejets définitifs :** `platform = "multi"`, LRU RAM `CefRequestContext`, `DeferWindowPos` cross-process, EcoQoS/`BELOW_NORMAL` sur CEF, scraping/polling CEF en boucle, dépendance J1 à la TikTok Business API.

## 2. Feuille de Route des Lots

| Lot | Périmètre | Protocole CEF | Spécification | Code Cloud livré |
| :--- | :--- | :---: | :--- | :--- |
| **C1** | Fusion « 1 seule app », Perf réelles, Liaison Chaîne <-> Session CEF & Format court | **v11 → v12** | `LOT-C1-SPEC.md` | `browser-runtime/src/keyboard_relay.rs` |
| **C2a** | OAuth YT par chaîne, Analytics v2, SQLite, Drift Guard, Ruban Timeline & CLI `analytics pulse`/`post-mortem` | Non | `LOT-C2A-SPEC.md` | `src/channel_analytics/{mod,store,youtube_oauth,youtube_api,tests}.rs`, `src/agent_cli/analytics.rs`, `src/agent_registry/catalog_cli_analytics.rs`, `timelineRetentionOverlay.ts` |
| **C3** | Isolation CDP `(page_id, session_id)`, Portes TikTok `human_verification.rs`, CSV TikTok 2 niveaux & 4 Recettes Sonde | Non | `LOT-C3-SPEC.md` | `src/sites/flow_browser/human_verification.rs` (câblé), `src/channel_analytics/{tiktok_csv,probes}.rs` |
| **C2b** | YouTube Reporting API v1 (`channel_reach_basic_a1` Impressions/CTR) & `creators_radar` TikTok oEmbed | Non | `LOT-C2B-SPEC.md` | `src/channel_analytics/youtube_reporting.rs`, `src/creators_radar/tiktok_oembed.rs` |

## 3. Garde-fous Invariants (Tous Lots)
- **Fichiers protégés :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`.
- **Modularité stricte :** `0` fichier Rust `> 204 800 o` (`200 Ko`), `0` fichier UI v2 `> 46 080 o` (`45 Ko`), `0` `#[allow(dead_code)]`, `0` `Command::new` brut, `100 %` `tokens.css`.
