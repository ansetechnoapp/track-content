# LOT-C2A-SPEC — Analytique YouTube Officielle, SQLite Unifié, Ruban Timeline & CLI Petit Agent

## 1. Câblage du module `src/channel_analytics/`
1. Déclarer `pub mod channel_analytics;` dans `src/desktop_main.rs` (les 6 fichiers cœur + `tests.rs` sont déjà livrés par le Cloud).
2. Exposer les RPC `analytics.pulse`, `analytics.post_mortem`, `analytics.video_for_project`, `analytics.sync_youtube`, `analytics.oauth.start`, `analytics.oauth.disconnect` dans un handler dédié `src/ui_bridge/analytics.rs` (ne pas dépasser 28 Ko dans `handlers.rs`).
3. Enregistrer les 3 schémas v1 livrés (`analytics-pulse-response.v1`, `analytics-probe-request.v1`, `analytics-tiktok-import-request.v1`) dans `src/agent_cli/schemas.rs`.

## 2. OAuth YouTube par chaîne (`youtube-channel-oauth:{channel_id}`)
1. Laisser `youtube-oauth:{account_id}` intact dans `creators_radar/keyring_store.rs`.
2. Relier le flux PKCE de `connections_hub/oauth_flows.rs` à `channel_analytics::youtube_oauth` : après échange du code, appeler `YOUTUBE_CHANNELS_MINE_URL` (`channels.list?part=snippet&mine=true`), remplir `external_channel_id` + `external_handle` sur la chaîne, et sauvegarder dans `youtube-channel-oauth:{channel_id}`.
3. Exposer aussi l'action « Ouvrir / Copier le lien OAuth dans la session CEF de cette chaîne ».
4. Documenter dans `connections_hub/guides.rs` le passage gratuit en *In Production* (évite la révocation 7 jours Google *Testing mode*) et afficher l'alerte non destructive `reauth_required` si le refresh renvoie `invalid_grant`.

## 3. Piliers, Items publiés & Audience Drift Guard
1. Ajouter idempotentement :
   - `default_style_variation_id TEXT` sur `channel_pillars` (hérité par `channel_plan_items.style_variation_id`)
   - `published_external_id TEXT`, `published_url TEXT`, `published_at_ms INTEGER` sur `channel_plan_items`.
2. Exposer `evaluate_pillar_drift` dans le résumé/board du plan de chaîne (`>= 1 000` impr. YT ou `>= 500` vues TikTok, `>= 72 h`, `>= 3` vidéos).

## 4. Ruban de rétention sur `<TimelineCanvasSurface>`
1. Importer `drawRetentionRibbon` + `RETENTION_RIBBON_HEIGHT_PX` depuis `timelineRetentionOverlay.ts` (déjà livré par le Cloud et compilé sous `pnpm check`).
2. Ajouter un toggle optionnel dans `UnifiedTimelineToolbar.svelte` (« Courbe de rétention ») qui charge `analytics.video_for_project` et passe `retentionOverlay` à `TimelineCanvasSurface.svelte` -> `renderTimelineCanvas(...)` en fin de passe (bande `0..52 px` en haut, indépendante de `scrollTopPx`).

## 5. CLI Petit Agent (`analytics pulse` & `analytics post-mortem`)
1. Déclarer `mod analytics;` dans `src/agent_cli/mod.rs` et ajouter la route `"analytics" => analytics::dispatch(&args[1..])` (1 ligne).
2. Compléter dans `src/agent_cli/analytics.rs` :
   - lecture de `ch.platform`, `ch.cef_session_id`, `ch.external_channel_id` (livrés en C1) dans `cmd_pulse`,
   - chargement de la composition active du projet lié dans `cmd_post_mortem` pour renseigner `composition_duration_us` et `clips: Vec<TimelineClipSpan>`.
3. Enregistrer `catalog_cli_analytics::cli_analytics_commands()` dans `src/agent_registry/mod.rs` et vérifier la parité `agent_full_coverage_contract`.
