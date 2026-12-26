# LOT-C3-SPEC — Isolation Agent Sonde CEF, Portes TikTok & CSV TikTok Studio 2 Niveaux

## 1. Correction des 3 bogues d'intrusion Agent -> Humain
1. **Zéro kill de session manuelle (`src/sites/media_helpers.rs:2017-2047`) :** si `flow_browser.is_process_running()` en mode manuel (`!is_controlled()`), `BrowserNavigateInSession` en mode sonde/background doit échouer proprement (`MANUAL_SESSION_ACTIVE`) au lieu d'appeler `switch_mode(true)` qui tue et relance Chromium.
2. **Onglet d'arrière-plan (`Command::OpenUrlInSession { background: true }`) :** propagé depuis C1 dans `flow_browser` et `host.rs` (`select_new = !background`), garantissant qu'aucune sonde agent ne vole `active_page_id`.
3. **Isolation CDP par `(page_id, session_id)` (`src/browser_agent_cli.rs` + `host.rs:607`) :**
   - Indexer `Event::PageTarget` avec la session propriétaire de la page.
   - Ajouter `--session <id>` sur `browser capture-target`, `browser screenshot` et `browser eval` dans `src/browser_agent_cli.rs` ; refuser en fail-closed (sans fallback `target_matches_host` cross-session) si aucune cible n'appartient à cette session.

## 2. Portes Anti-Bot TikTok (`src/sites/flow_browser/human_verification.rs`)
- Déjà implémenté et testé dans le bundle Cloud (`TikTokLogin` + `TikTokSecurityChallenge`). Vérifier l'intégration avec les messages d'état UI et les tests `cargo test human_verification`.

## 3. CSV TikTok Studio 2 Niveaux & Recettes Sonde
- Brancher `analytics import-tiktok-csv` (RPC `analytics.import_tiktok_csv` + UI bouton « Importer CSV TikTok Studio » dans la vue chaîne TikTok).
- Brancher `analytics probe` sur `channel_analytics::probes::build_probe_plan` en injectant les vrais états temps réel (`cef_session_id`, `tabs_locked`, `manual_session_active`, `human_verification_gate`) et journaliser chaque run dans `analytics_probe_runs` + fichier compact `studio-pulse-<channel>-<recipe>.json`.
