# LOT-C2B-SPEC — YouTube Reporting API v1 (Impressions/CTR) & Veille TikTok oEmbed (`creators_radar`)

## 1. YouTube Reporting API v1 (`src/channel_analytics/youtube_reporting.rs`)
1. Exposer la sous-commande CLI `analytics reporting-sync --channel <id>` et le RPC `analytics.reporting_sync` appelant `YouTubeReportingV1Client::ensure_reach_job`, `list_reports`, `download_report_csv`, `parse_reach_basic_csv`, puis `store.merge_video_reach_metrics(...)` (sans jamais écraser les courbes de rétention v2).
2. Documenter dans `connections_hub/guides.rs` l'activation de la 3e API GCP (*YouTube Reporting API*) et la latence normale de 24–48 h avant disponibilité du premier rapport `channel_reach_basic_a1`.

## 2. Veille TikTok oEmbed sans clé (`src/creators_radar/tiktok_oembed.rs`)
1. Déclarer `pub mod tiktok_oembed;` dans `src/creators_radar/mod.rs` (module déjà livré par le Cloud avec validation anti-SSRF et tests unitaires).
2. Migrer idempotentement `creators_radar` (`store.rs`) pour ajouter `platform TEXT NOT NULL DEFAULT 'youtube'` et `external_creator_id TEXT` (en préservant 100 % des chaînes YouTube existantes).
3. Exposer le RPC `creators.pin_tiktok_url` + bouton humain 1-clic « Épingler TikTok » dans `CreatorsRadarManageDrawer.svelte` / `CreatorsRadarView.svelte` (zéro polling CEF automatisé).
