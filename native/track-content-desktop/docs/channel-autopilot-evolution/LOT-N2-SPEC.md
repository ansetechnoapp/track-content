# LOT-N2-SPEC — Hub Créateurs, Détecteur d'Outliers, Lecteur Propre & Patterns Horodatés par Niche

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-11  
> **Plan parent :** `native/track-content-desktop/docs/channel-autopilot-evolution/MASTER-PLAN.md`  
> **Prérequis validé :** Lot N1 (`src/workspace_hub/`, `workspaceHub.svelte.ts`)  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N2-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(203 436 o — 0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(44 995 o)*
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(31 917 o)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` octets).
- **0 fichier UI v2 > 45 Ko** (`46 080` octets).
- Chaque nouveau fichier Rust de `src/creators_radar/` < `36 000` o ; `src/agent_cli.rs` < `69 000` o ; `src/ui_bridge/handlers.rs` < `24 000` o ; `CreatorsRadarView.svelte` < `28 000` o ; `CreatorsVideoPlayerModal.svelte` < `24 000` o ; `ProductionScreen.svelte` < `12 000` o.
- **Zéro `#[allow(dead_code)]` ajouté.**
- **100 % variables CSS `tokens.css` (thèmes Clair & Sombre).**

### Nouveaux fichiers à créer
1. `native/track-content-desktop/src/creators_radar/mod.rs` *(DTOs publics `CreatorRecord`, `CreatorVideoRecord`, `VideoPatternRecord`, `RadarSummary`, `SyncReport`, `RadarError`, helpers d'accès — < 12 Ko)*
2. `native/track-content-desktop/src/creators_radar/keyring_store.rs` *(stockage sécurisé de la clé YouTube Data API v3 par `account_id` dans Windows Keyring via `keyring::Entry::new("TrackContentDesktop", ...)` — jamais en SQLite ni dans les logs — < 6 Ko)*
3. `native/track-content-desktop/src/creators_radar/youtube.rs` *(parseurs déterministes URL/ID/handle, parseur Atom/RSS YouTube pur Rust sans nouvelle crate, parseur ISO 8601 `PT...`, détection Shorts, calcul médiane/outlier/discovery, extracteur d'indices sponsors, clients HTTP `reqwest::blocking` RSS + oEmbed + YouTube Data v3 — < 28 Ko)*
4. `native/track-content-desktop/src/creators_radar/store.rs` *(store SQLite auto-initialisé `CreatorsRadarStore`, tables `radar_creators`, `radar_videos`, `radar_video_patterns`, CRUD créateurs/vidéos/patterns isolés par `channel_id`, synchronisation, découverte, promotion de brief + suite de tests unitaires — < 35 Ko ; découper `store_videos.rs` si proche de 32 Ko)*
5. `native/track-content-desktop/src/agent_cli/creators.rs` *(15 routes CLI déterministes `creators *` avec validation JSON stricte et notification `cli_notify::notify_event("creators.updated", ...)` — < 18 Ko)*
6. `native/track-content-desktop/src/ui_bridge/creators_radar.rs` *(15 handlers JSON-RPC `creators.*` + émission `PushEvent::new("creators.updated", summary)` — < 18 Ko)*
7. `native/track-content-desktop/src/agent_registry/catalog_cli_creators.rs` *(enregistrement SSOT des 15 commandes CLI `creators.*` avec `ui_rpc_equivalents` 1:1 — < 14 Ko)*
8. `native/track-content-desktop/schemas/creators-creator-request.v1.schema.json` *(schéma Draft 2020-12 strict ajout de créateur suivi)*
9. `native/track-content-desktop/schemas/creators-pattern-request.v1.schema.json` *(schéma Draft 2020-12 strict ajout de pattern technique horodaté)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/creatorsRadar.svelte.ts` *(store Svelte 5 dédié à la veille créateurs, filtres, lecteur propre, patterns et pont 1-clic vers `production` — < 14 Ko)*
11. `native/track-content-desktop/resources/ui-v2/src/components/production/CreatorsRadarView.svelte` *(vue Hub Créateurs & Veille par niche : 4 sous-onglets Suivis / Ça cartonne / Découverte / À creuser, suivi chaîne, import URL, clé API YouTube v3, cartes vidéo — < 28 Ko)*
12. `native/track-content-desktop/resources/ui-v2/src/components/production/CreatorsVideoPlayerModal.svelte` *(lecteur vidéo épuré sans suggestions `youtube-nocookie.com/embed/...` + repli Navigateur intégré + panneau Patterns Techniques horodatés + bouton « Lancer une production » — < 24 Ko)*

### Fichiers existants à modifier (modifications chirurgicales)
1. `native/track-content-desktop/src/desktop_main.rs` *(déclarer `pub mod creators_radar;`)*
2. `native/track-content-desktop/src/agent_cli.rs` *(déclarer `mod creators;`, router `["creators", rest @ ..]` vers `creators::dispatch(rest)` et ajouter 1 ligne dans `print_help()`)*
3. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"creators-creator-request.v1.schema.json"` et `"creators-pattern-request.v1.schema.json"` dans `SCHEMAS`)*
4. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_creators;` et l'inclure dans `registry()`)*
5. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod creators_radar;`)*
6. `native/track-content-desktop/src/ui_bridge/handlers.rs` *(router `m if m.starts_with("creators.") => super::creators_radar::dispatch(m, &request.params, context, &mut events)`)*
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les nouveaux fichiers créés dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
8. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(relayer `'creators.updated'` vers `creatorsRadar.applyPush(payload)`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionScreen.svelte` *(ajouter le sélecteur segmenté en haut `Hub Créateurs & Veille | Atelier de production` et monter `CreatorsRadarView` paresseusement via `AsyncView`)*
10. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(fermer `creatorsRadar.closePlayer()` sur `Escape` et monter paresseusement `CreatorsVideoPlayerModal` via `AsyncView` lorsque `creatorsRadar.activePlayerVideo` est non nul)*
11. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(occlusion CEF : inclure `creatorsRadar.activePlayerVideo !== null` dans `externalOverlayActive` et le `$effect`)*
12. `native/track-content-desktop/resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` *(occlusion CEF : inclure `creatorsRadar.activePlayerVideo !== null` dans `overlayOccluding` et le `$effect`)*

---

## Étape 1 — Socle Rust `src/creators_radar/` (SQLite par niche + Keyring + RSS/YouTube + Outliers)

### 1.1 Schéma SQLite dans `CreatorsRadarStore::from_database(database: Database)`
Ne **pas** modifier `src/storage.rs`. Configurer `database.connection.busy_timeout(Duration::from_secs(2))` puis exécuter `execute_batch`:

```sql
CREATE TABLE IF NOT EXISTS radar_creators (
    creator_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    youtube_channel_id TEXT NOT NULL,
    handle TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL,
    avatar_url TEXT NOT NULL DEFAULT '',
    subscriber_count INTEGER,
    baseline_views REAL NOT NULL DEFAULT 0.0,
    notes TEXT NOT NULL DEFAULT '',
    last_synced_at_ms INTEGER,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, youtube_channel_id)
);

CREATE INDEX IF NOT EXISTS idx_radar_creators_channel
    ON radar_creators(channel_id, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS radar_videos (
    video_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    creator_id TEXT,
    youtube_video_id TEXT NOT NULL,
    creator_title TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    thumbnail_url TEXT NOT NULL DEFAULT '',
    video_url TEXT NOT NULL,
    published_at_ms INTEGER NOT NULL DEFAULT 0,
    duration_sec INTEGER NOT NULL DEFAULT 0,
    is_short INTEGER NOT NULL DEFAULT 0,
    view_count INTEGER NOT NULL DEFAULT 0,
    like_count INTEGER NOT NULL DEFAULT 0,
    comment_count INTEGER NOT NULL DEFAULT 0,
    outlier_ratio REAL NOT NULL DEFAULT 0.0,
    discovery_ratio REAL NOT NULL DEFAULT 0.0,
    source_kind TEXT NOT NULL DEFAULT 'followed_rss',
    status TEXT NOT NULL DEFAULT 'inbox',
    watched INTEGER NOT NULL DEFAULT 0,
    user_notes TEXT NOT NULL DEFAULT '',
    sponsors_json TEXT NOT NULL DEFAULT '[]',
    synced_at_ms INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, youtube_video_id)
);

CREATE INDEX IF NOT EXISTS idx_radar_videos_channel_tab
    ON radar_videos(channel_id, is_short, status, published_at_ms DESC);

CREATE INDEX IF NOT EXISTS idx_radar_videos_channel_outlier
    ON radar_videos(channel_id, is_short, outlier_ratio DESC);

CREATE TABLE IF NOT EXISTS radar_video_patterns (
    pattern_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    video_id TEXT NOT NULL,
    start_sec INTEGER NOT NULL,
    end_sec INTEGER NOT NULL,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    technique_notes TEXT NOT NULL DEFAULT '',
    target_capability TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_radar_patterns_video
    ON radar_video_patterns(video_id, start_sec ASC);
```

### 1.2 Respect strict de l'isolation Compte / Chaîne / Verrou (Lot N1)
- Chaque lecture résout par défaut le couple `(active_account_id, active_channel_id)` via `WorkspaceHubStore` (ou vérifie qu'un `channel_id` explicitement passé appartient bien au compte actif).
- **Respect du verrou N1 :** toute mutation (`add_creator`, `remove_creator`, `sync`, `add_video_by_url`, `update_video`, `discover`, `add_pattern`, `delete_pattern`, `save/delete_api_key`) vérifie d'abord que la session workspace active n'est **pas verrouillée** (`account_locked`).
- Les créateurs, vidéos et patterns d'une niche `channel_a` ne fuient **jamais** dans `channel_b` ni dans un autre compte.

### 1.3 Keyring par compte (`src/creators_radar/keyring_store.rs`)
- Service Windows Keyring : `"TrackContentDesktop"` (cohérent avec `src/sites.rs`).
- Nom d'entrée : `format!("youtube-api-v3:{account_id}")`.
- Fonctions : `has_youtube_api_key(account_id) -> bool`, `load_youtube_api_key(account_id) -> Result<Option<String>, RadarError>`, `save_youtube_api_key(account_id, key) -> Result<(), RadarError>`, `delete_youtube_api_key(account_id) -> Result<(), RadarError>`.
- Validation de la clé avant enregistrement : non vide après trim, `16..=128` caractères ASCII sans espaces.
- **Sécurité absolue :** la clé API n'est **jamais** persistée dans SQLite ni renvoyée dans aucune réponse JSON (`apiKeyConfigured: bool` uniquement).

### 1.4 Moteur YouTube, RSS, Shorts, Outliers & Sponsors (`src/creators_radar/youtube.rs`)
Toutes les fonctions de parsing et de calcul doivent être **pures et testables hors-ligne** :
1. **`extract_youtube_video_id(input: &str) -> Option<String>` :**
   - Gère `https://www.youtube.com/watch?v=ID`, `https://youtu.be/ID`, `https://www.youtube.com/shorts/ID`, `https://www.youtube.com/embed/ID`, `https://m.youtube.com/watch?v=ID`, ou un identifiant brut de 11 caractères `[A-Za-z0-9_-]{11}`.
   - Retourne aussi un booléen `url_is_short` si le chemin contient `/shorts/`.
2. **`parse_channel_reference(input: &str) -> Result<ChannelRefInput, RadarError>` :**
   - Accepte `UC...` (24 caractères commençant par `UC`), `https://www.youtube.com/channel/UC...`, `https://www.youtube.com/@handle`, ou `@handle`.
   - En synchro réseau, si seul un `@handle` est fourni sans `youtube_channel_id`, résout la page `https://www.youtube.com/@handle` (Client `reqwest::blocking`, User-Agent standard, timeout 12 s) pour extraire `"externalId":"UC..."` ou `channel_id=UC...` ainsi que le titre de la chaîne.
3. **`parse_youtube_rss_feed(xml: &str) -> Vec<ParsedFeedVideo>` :**
   - Parse le flux officiel `https://www.youtube.com/feeds/videos.xml?channel_id={UC...}` en Rust pur (sans ajouter de crate XML) :
     - Extrait pour chaque `<entry>...</entry>` : `youtube_video_id` (`<yt:videoId>`), `creator_title` (`<author><name>`), `title` (`<title>`), `published_at_ms` (`<published>` via `time::OffsetDateTime::parse(..., &Rfc3339)`), `description` (`<media:description>`), `thumbnail_url` (`<media:thumbnail url="...">` avec fallback `https://i.ytimg.com/vi/{id}/hqdefault.jpg`), `view_count` (`<media:statistics views="...">`).
     - Décode les entités XML standard (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&#x...;`).
4. **`parse_iso8601_duration_sec(raw: &str) -> u32` & détection Shorts :**
   - Parse `PT1H2M15S`, `PT16M5S`, `PT48S` -> secondes exactes.
   - `detect_is_short(duration_sec, video_url, title)`: `true` si `(duration_sec > 0 && duration_sec <= 60)` OU `video_url.contains("/shorts/")` OU `title.to_ascii_lowercase().contains("#shorts")`.
5. **Calcul d'Outliers déterministe (`compute_median_views` & `recompute_creator_outliers`) :**
   - Sur toutes les vidéos **non-Shorts** d'un créateur avec `view_count > 0`, calculer la **médiane** (`baseline_views`) — plus robuste que la moyenne contre une vidéo virale isolée.
   - Mettre à jour `radar_creators.baseline_views` et, pour chaque vidéo non-Short du créateur :
     - `outlier_ratio = if baseline_views > 0.0 { (view_count as f64 / baseline_views) } else { 0.0 }` (arrondi à 2 décimales à l'affichage).
   - Pour les vidéos issues de `discover` (YouTube Data API v3), si `subscriber_count > 0` : `discovery_ratio = view_count as f64 / subscriber_count as f64`.
6. **Détecteur léger d'indices sponsors (`extract_sponsor_hints(description: &str) -> Vec<String>`) :**
   - Scanne les lignes de la description contenant un signal de sponsoring (`sponsor`, `partenaire`, `code promo`, `code `, `merci à`, `grâce à`, `soutenu par`, `sponsored by`, `use code`, `partner`) et extrait les noms de domaines/marques propres (hors `youtube.com`, `youtu.be`, `twitter.com`, `x.com`, `instagram.com`, `tiktok.com`, `discord.gg`, `linkedin.com`), dédupliqués, max 5 entrées.
7. **Sync & Découverte réseau (`reqwest::blocking`, timeout 12 s) :**
   - `sync_creators(channel_id, creator_id_opt)`:
     - Pour chaque créateur suivi, télécharge le flux RSS officiel (`feeds/videos.xml?channel_id=...`), upserte les vidéos (en préservant `status`, `watched`, `user_notes` déjà saisis par l'utilisateur !).
     - Si une clé YouTube Data v3 existe dans le Keyring du compte actif, appelle en lot `videos?part=contentDetails,statistics,snippet&id=...` (par tranches de 50) + `channels?part=statistics,snippet&id=...` pour enrichir `duration_sec`, `is_short`, `view_count`, `like_count`, `comment_count`, `subscriber_count`, `avatar_url`.
     - Recalcule les `baseline_views` et `outlier_ratio` de chaque créateur synchronisé.
   - `discover_videos(channel_id, query, max_results)`:
     - Requiert une clé YouTube Data v3 enregistrée sur le compte actif (retourne erreur claire `youtube_api_key_missing` sinon, avec consigne explicite).
     - Interroge `search?part=snippet&type=video&videoDuration=medium&order=viewCount&q=...`, enrichit via `videos` et `channels`, filtre les Shorts (`duration_sec <= 60`) et les créateurs déjà suivis dans la niche, calcule `discovery_ratio`, enregistre avec `source_kind = "discovery_api"` et retourne la liste triée par `discovery_ratio DESC`.
   - `add_video_by_url(channel_id, url, status)`:
     - Extrait `youtube_video_id`, interdit les URL non-YouTube, tente YouTube oEmbed (`https://www.youtube.com/oembed?url=...&format=json`) et Data v3 si clé configurée (ou accepte des champs optionnels `title`/`creator_title` en offline/CLI), insère ou met à jour dans `radar_videos` avec `source_kind = "manual_url"` et `status` (`"to_study"` par défaut).

### 1.5 Patterns techniques horodatés (`radar_video_patterns`)
- `category` strictement dans : `"hook" | "pacing" | "motion" | "transition" | "audio" | "packaging" | "narrative"`.
- `start_sec >= 0`, `end_sec >= start_sec` (max `86400`), `title` 1..=120 caractères, `technique_notes` max 2000 caractères, `target_capability` max 120 caractères (ex. `"stage.camera_25d"`, `"motion.press_clipping"`, `"audio.sfx_riser"`).
- Ces patterns seront consommés directement par le **Lot N3 (`Capability Lab`)** pour lancer des benchmarks de reproduction 10–20 s.

---

## Étape 2 — Parité 100 % Agent-First : CLI `creators *`, RPC `creators.*`, Schémas v1 & Registre SSOT

### 2.1 Schémas JSON v1 (`native/track-content-desktop/schemas/`)
Créer 2 schémas stricts Draft 2020-12 (`additionalProperties: false`) et les enregistrer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `creators-creator-request.v1.schema.json` (`channel_input` ou `youtube_channel_id`, `handle?`, `title?`, `notes?`, `subscriber_count?`, `avatar_url?`).
2. `creators-pattern-request.v1.schema.json` (`start_sec`, `end_sec`, `category`, `title`, `technique_notes?`, `target_capability?`).

### 2.2 Commandes CLI (`src/agent_cli/creators.rs` + branchement dans `src/agent_cli.rs`)
Exposer ces **15 routes déterministes** (toutes sortent du JSON propre via `super::print_json` et notifient UI v2 via `cli_notify::notify_event("creators.updated", ...)` sur mutation) :
1. `creators summary [--channel-id <id>]`
2. `creators list [--channel-id <id>]`
3. `creators add <request.json>`
4. `creators remove <creator-id>`
5. `creators sync [--creator-id <id>] [--include-shorts]`
6. `creators videos list [--tab followed|outliers|discovery|to_study] [--creator-id <id>] [--include-shorts] [--limit <n>]`
7. `creators videos add-url <url> [--status to_study|inbox] [--title <text>] [--creator-title <text>]`
8. `creators videos update <video-id> [--status inbox|to_study|benchmarked|dismissed] [--watched true|false] [--notes <text>]`
9. `creators discover <query> [--max-results <n>]`
10. `creators patterns list <video-id>`
11. `creators patterns add <video-id> <request.json>`
12. `creators patterns delete <pattern-id>`
13. `creators api-key status`
14. `creators api-key save <api-key>`
15. `creators api-key delete`

### 2.3 Handlers RPC UI v2 (`src/ui_bridge/creators_radar.rs` + dispatch dans `src/ui_bridge/handlers.rs`)
Exposer les **15 méthodes RPC 1:1** (chaque mutation pousse `PushEvent::new("creators.updated", summary)`) :
- `creators.summary`
- `creators.list`
- `creators.add`
- `creators.remove`
- `creators.sync`
- `creators.videos.list`
- `creators.videos.add_url`
- `creators.videos.update`
- `creators.discover`
- `creators.patterns.list`
- `creators.patterns.add`
- `creators.patterns.delete`
- `creators.api_key.status`
- `creators.api_key.save`
- `creators.api_key.delete`

### 2.4 Registre SSOT (`src/agent_registry/catalog_cli_creators.rs`)
Enregistrer les **15 commandes CLI** (`cli.creators.*`) sous `Domain::Sites` — **sans modifier l'enum `Domain`** — avec :
- `ui_rpc_equivalents` contenant **exactement** le nom de la méthode `creators.*` correspondante (100 % couvert par `agent_full_coverage_contract`, **0 exception ajoutée** à `ALLOWED_UNMAPPED_RPCS`),
- `schema_id` pointant vers `Some("creators-creator-request.v1")` / `Some("creators-pattern-request.v1")`,
- `keywords` bilingues FR/EN (`youtube`, `createurs`, `creators`, `radar`, `veille`, `outliers`, `ca cartonne`, `decouverte`, `discovery`, `pattern`, `reference`, `niche`, `sponsors`, `rss`).

---

## Étape 3 — Interface UI v2 Svelte 5 (`ProductionScreen` + `CreatorsRadarView` + Lecteur Propre + Occlusion CEF)

### 3.1 Store dédié (`resources/ui-v2/src/lib/creatorsRadar.svelte.ts`, < 14 Ko)
- État réactif `$state` : `summary`, `creators`, `videos`, `activeTab: 'followed' | 'outliers' | 'discovery' | 'to_study'`, `selectedCreatorFilterId`, `includeShorts` (défaut `false`), `apiKeyConfigured`, `syncing`, `discovering`, `loading`, `error`, `notice`, `activePlayerVideo`, `activePatterns`, `discoveryQuery`.
- Méthodes : `loadAll()`, `loadVideos()`, `addCreator(channelInput, notes?)`, `removeCreator(creatorId)`, `sync(creatorId?)`, `addVideoUrl(url)`, `updateVideo(videoId, patch)`, `discover(query)`, `openPlayer(video)`, `closePlayer()`, `addPattern(videoId, payload)`, `deletePattern(patternId)`, `saveApiKey(key)`, `deleteApiKey()`, `applyPush(payload)`, `buildProductionBrief(video, patterns, channelDna): string`.
- Utiliser `$state.snapshot(...)` avant tout clonage d'objet issu d'un store `$state`.

### 3.2 Intégration dans `ProductionScreen.svelte` (sans créer d'écran supplémentaire dans la Sidebar)
- Ajouter en haut de `ProductionScreen.svelte` une barre segmentée propre :
  - **`Hub Créateurs & Veille`** (onglet de veille par niche — charge `CreatorsRadarView.svelte` via `<AsyncView />`),
  - **`Atelier de production`** (conserve intégralement les 4 étapes existantes `01 Profil` → `04 Revue humaine`).
- **Pont 1-clic « Produire depuis cette référence » :**
  - Depuis une carte vidéo ou depuis `CreatorsVideoPlayerModal.svelte`, cliquer **`Lancer une production`** :
    1. bascule `ProductionScreen` sur l'onglet **`Atelier de production`** et l'étape **`02 Brief et sources`** (`production.setStage(1)`),
    2. sélectionne automatiquement `workspaceHub.activeChannel?.dna.defaultRecipeId` si la recette existe dans `production.recipes`,
    3. pré-remplit `production.brief` avec un brief structuré prêt à l'emploi (niche, titre de référence, créateur, URL, ratio outlier, sponsors détectés, patterns techniques horodatés et contraintes de `ChannelDna`),
    4. ferme le lecteur vidéo et affiche un toast de confirmation via `app.notify('success', ...)`.

### 3.3 `CreatorsRadarView.svelte` (< 28 Ko) & `CreatorsVideoPlayerModal.svelte` (< 24 Ko)
- **100 % variables CSS de `tokens.css`** (thèmes Clair & Sombre, zéro couleur codée en dur hors pastille d'accent dynamique).
- **`CreatorsRadarView.svelte` :**
  - Bandeau niche active (`workspaceHub.activeChannel.name` + nombre de créateurs suivis + bouton `Synchroniser` + état clé YouTube Data v3 cliquable pour saisir/retirer la clé dans le Keyring du compte actif).
  - Barre rapide 2 actions : `+ Suivre une chaîne (@handle ou URL)` et `+ Coller une URL vidéo`.
  - 4 sous-onglets (`Suivis`, `Ça cartonne`, `Découverte`, `À creuser`) + filtre par créateur + case discrète `Inclure les Shorts` (décochée par défaut).
  - Dans `Découverte`, champ de recherche pré-rempli par `workspaceHub.activeChannel.nicheTopic` + bouton `Rechercher des outsiders` (explique proprement comment renseigner la clé gratuite YouTube Data v3 si absente).
  - Grille de cartes vidéo : miniature 16:9 (`hqdefault.jpg`), durée formatée (`MM:SS`), nom du créateur, vues, badge coloré `Outlier ×2.7` / `Découverte ×120`, badges sponsors détectés, bouton `Regarder`, bascule `À creuser`, et bouton `Produire`.
- **`CreatorsVideoPlayerModal.svelte` :**
  - Lecteur 16:9 épuré (`<iframe src="https://www.youtube-nocookie.com/embed/{youtubeVideoId}?rel=0&modestbranding=1" ...>`) sans barre de suggestions ni algorithme, avec bouton de secours **`Ouvrir dans le Navigateur intégré`** (`browser.call('browser.open_url', { url: video.videoUrl })` + `app.openScreen('browser')`).
  - Panneau latéral droit : actions (`Marquer vue`, `À creuser`, `Lancer une production`), notes personnelles sauvegardées, description dépliable, et **éditeur complet de Patterns Techniques horodatés** (`Début s`, `Fin s`, `Catégorie`, `Titre`, `Notes techniques`, `Capacité cible`) + liste des patterns enregistrés.
- **Occlusion CEF & `Escape` (OBLIGATOIRE) :**
  - `NavigatorWorkspace.svelte` et `HyperframesStudioWorkspace.svelte` doivent inclure `creatorsRadar.activePlayerVideo !== null` dans leur condition d'overlay et dans leur `$effect` de `syncViewport`.
  - `App.svelte` doit fermer `creatorsRadar.closePlayer()` sur `Escape` (avant `browser` / `popover`) et monter `CreatorsVideoPlayerModal` paresseusement via `<AsyncView />`.

---

## Étape 4 — Tests Obligatoires & Portes de Validation Séquentielles

### 4.1 Tests unitaires obligatoires dans `src/creators_radar/` (min. 8 tests, 100 % hors-ligne sans appel réseau)
1. `youtube_url_and_channel_parsers_handle_standard_shorts_and_handles` : vérifie `watch?v=`, `youtu.be/`, `/shorts/`, `/embed/`, ID brut, `@handle` et `UC...`, et rejette les URL non-YouTube.
2. `rss_atom_parser_extracts_entries_thumbnails_views_and_entities` : parse un flux XML Atom YouTube réaliste avec entités `&amp;` / `&#39;`, vues `<media:statistics>` et miniature.
3. `iso8601_duration_and_shorts_filter_exclude_sub_60s_videos` : vérifie `PT45S`, `PT1M0S`, `PT1M1S`, `PT16M5S`, `PT1H2M3S` et la détection Shorts (durée `<= 60`, URL `/shorts/`, tag `#shorts`).
4. `outlier_ratio_uses_non_short_median_and_preserves_user_triage_on_resync` : importe 5 vidéos d'un créateur (dont 1 Short exclu et 1 vidéo virale `4×` la médiane), vérifie la médiane et le ratio exact, puis ré-importe les mêmes vidéos et vérifie que `status = 'to_study'`, `watched = true` et `user_notes` ne sont **pas** écrasés.
5. `sponsor_hint_extractor_detects_brands_and_ignores_social_links` : extrait des sponsors réalistes depuis une description YouTube tout en ignorant `youtube.com`, `x.com`, `instagram.com`, `discord.gg`.
6. `creators_videos_and_patterns_are_strictly_isolated_per_niche_and_account` : crée 2 niches (`ch_tech`, `ch_finance`), ajoute créateurs/vidéos/patterns dans chaque niche et vérifie qu'aucune fuite croisée n'existe.
7. `locked_account_blocks_creators_mutations` : verrouille un compte protégé par PIN (via `WorkspaceHubStore`) et vérifie que `add_creator`, `add_video_by_url` et `add_pattern` renvoient `account_locked`.
8. `creators_request_payloads_validate_against_v1_schemas` : valide avec `jsonschema::validator_for` des payloads valides et invalides contre `creators-creator-request.v1.schema.json` et `creators-pattern-request.v1.schema.json`.

### 4.2 Portes bloquantes (exécuter séquentiellement — TOUTES code retour 0)
1. **Contrôle garde-fous & tailles :**
   - Vérifier que `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts` et `scripts/bridge-watch.ps1` sont **non modifiés**.
   - Vérifier les tailles exactes en octets : **0 fichier Rust > 204 800 o**, **0 fichier UI v2 > 46 080 o**, **0 `#[allow(dead_code)]` ajouté**.
2. **UI v2 :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   -> **0 erreur svelte-check**, `dist/` reconstruit.
3. **Rust Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings
   ```
   -> **code 0 (0 warning, 0 erreur)**.
4. **Tests ciblés + contrats :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop creators_radar --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2 -- --test-threads=1
   ```
   -> **100 % PASS**.
5. **Smoke tests CLI lecture seule (sur le binaire debug compilé) :**
   ```powershell
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- creators summary
   cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- agent search "youtube outliers createurs pattern"
   ```
   -> **code 0**, JSON valide avec résumé de la niche active et les commandes `cli.creators.*` remontées en tête.
6. **Porte de maintenance unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests
   ```
   -> **PASS** sur toutes les portes actives.
7. **Rapport obligatoire :** écrire `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N2-REPORT.md` avec : liste des fichiers créés/modifiés + tailles exactes en octets, résultats de chaque porte, sorties JSON des smoke tests CLI et confirmation de 0 régression sur les fichiers protégés.
