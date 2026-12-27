# LOT-N2-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Post-N2

Date : 2026-12-11  
Périmètre audité : **24 fichiers** (`LOT-N2-REPORT.md`, 10 fichiers Rust `creators_radar` / CLI / RPC / Registre, 2 schémas JSON v1, 8 fichiers UI v2 + raccordements `agent_cli.rs`, `handlers.rs`, `parity_contract_tests.rs`, `NavigatorWorkspace.svelte`, `HyperframesStudioWorkspace.svelte`)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (2 critiques, 2 hauts, 1 moyen) avant validation définitive du Lot N2 et lancement du Lot N3 (`Capability Lab`).**

---

## Garde-fous absolus pendant les corrections
- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `scripts/bridge-watch.ps1`.
- **Ne pas ajouter de maquettes/captures hors périmètre** (aucune écriture dans `design/` ni `docs/interface-ui-ux-reference.md`).
- **Plafonds stricts :** 0 fichier Rust > `204 800` o, 0 fichier UI v2 > `46 080` o, chaque fichier de `src/creators_radar/` < `36 000` o, `CreatorsRadarView.svelte` < `28 000` o, `CreatorsVideoPlayerModal.svelte` < `24 000` o.
- **Zéro code mort :** `0 #[allow(dead_code)]` ajouté, `0 warning` Clippy (`--bins --tests -- -D warnings`), `0 erreur` `svelte-check`, `dist/` reconstruit via `pnpm build`.

---

## Correctif 1 (CRITIQUE — `add_video_by_url` sans clé API : Shorts ignorés, miniature vide, échec oEmbed & écrasement de lien créateur) — `src/creators_radar/store_videos.rs`

### Problèmes constatés
Dans `native/track-content-desktop/src/creators_radar/store_videos.rs::add_video_by_url` :
1. `is_short` est calculé par `detail.as_ref().is_some_and(|value| youtube::detect_is_short(value.duration_sec, &video_url, &value.title))`. En mode par défaut **sans clé YouTube Data v3** (`detail == None`), coller `https://www.youtube.com/shorts/ID` ou une vidéo contenant `#shorts` enregistre `is_short = 0` (`false`).
2. `thumbnail_url` est enregistré à `""` (chaîne vide) quand `detail == None` au lieu du fallback canonique `https://i.ytimg.com/vi/{video_id}/hqdefault.jpg`.
3. `youtube::fetch_oembed(&video_url)?` fait échouer immédiatement l'import si oEmbed renvoie 401/403 (ex. intégration désactivée), même quand une clé YouTube Data v3 est configurée et pourrait fournir le titre/auteur.
4. Sur `ON CONFLICT(channel_id, youtube_video_id) DO UPDATE`, `creator_id = excluded.creator_id` écrase à `NULL` l'appartenance à un créateur suivi existant et `source_kind = 'manual_url'` écrase `'followed_rss'`.

### Correction exacte
Dans `src/creators_radar/store_videos.rs::add_video_by_url` :
1. Charger la clé API en best-effort (`let api_key = keyring_store::load_youtube_api_key(&context.account_id).ok().flatten();`).
2. Si `resolved_title.is_none() || resolved_creator.is_none()`, appeler `youtube::fetch_oembed(&video_url)` :
   - en cas d'erreur, ne propager l'erreur **que si `api_key.is_none()`** ; sinon continuer pour laisser `fetch_video_details` résoudre les métadonnées.
3. Calculer systématiquement :
   ```rust
   let resolved_thumbnail = detail
       .as_ref()
       .map(|value| value.thumbnail_url.trim())
       .filter(|value| !value.is_empty())
       .map(str::to_owned)
       .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", reference.video_id));
   let is_short = youtube::detect_is_short(
       detail.as_ref().map_or(0, |value| value.duration_sec),
       &video_url,
       &resolved_title,
   );
   ```
4. Dans la clause `ON CONFLICT(channel_id, youtube_video_id) DO UPDATE`, préserver le créateur suivi et la source RSS existants :
   ```sql
   creator_id=COALESCE(excluded.creator_id, radar_videos.creator_id),
   source_kind=CASE WHEN radar_videos.source_kind='followed_rss'
       THEN radar_videos.source_kind ELSE excluded.source_kind END,
   ```

---

## Correctif 2 (CRITIQUE — Lecteur vidéo au-dessus de l'écran de verrouillage PIN & mutations non désactivées si verrouillé) — `App.svelte` & `CreatorsVideoPlayerModal.svelte`

### Problèmes constatés
1. `CreatorsVideoPlayerModal.svelte` utilise `.player-backdrop { z-index: 10000; }` alors que l'écran de verrouillage `WorkspaceHubModal.svelte` utilise `z-index: 1000`. Si la session se verrouille (via CLI `workspace account lock` ou push `workspace.changed`) alors que le lecteur vidéo est ouvert, le lecteur reste affiché **par-dessus l'écran de déverrouillage PIN** et bloque l'accès.
2. Dans `App.svelte::onKeydown`, la branche `if (event.key === 'Escape' && creatorsRadar.activePlayerVideo)` est exécutée **avant** `if (workspaceHub.locked) return;`.
3. Dans `CreatorsVideoPlayerModal.svelte`, les boutons de mutation (`Marquer vue`, `À creuser`, `Ajouter le pattern`, `Supprimer`, `Enregistrer les notes`) ne vérifient pas `workspaceHub.locked`, et un clic sur `.player-backdrop` ne ferme pas la modale.

### Correction exacte
1. Dans `resources/ui-v2/src/App.svelte` :
   - Déplacer `if (workspaceHub.locked) return;` **avant** `if (event.key === 'Escape' && creatorsRadar.activePlayerVideo)`.
   - Monter le lecteur uniquement hors session verrouillée :
     ```svelte
     {#if creatorsRadar.activePlayerVideo && !workspaceHub.locked}
       <AsyncView loader={loadCreatorsVideoPlayer} compact />
     {/if}
     ```
2. Dans `resources/ui-v2/src/components/production/CreatorsVideoPlayerModal.svelte` :
   - Importer `workspaceHub` depuis `../../lib/workspaceHub.svelte`.
   - Désactiver (`disabled={busy || workspaceHub.locked ...}`) tous les boutons de mutation (`Marquer vue`, `À creuser`, `Ajouter le pattern`, suppression d'un pattern, `Enregistrer les notes`).
   - Ajouter la fermeture au clic extérieur sur `.player-backdrop` (`onclick={(event) => { if (event.target === event.currentTarget) close(); }}`).

---

## Correctif 3 (HAUT — Compteurs `summary()`, tri chronologique de `Suivis`/`À creuser` & remise à zéro `outlier_ratio` des Shorts) — `store.rs` & `store_videos.rs`

### Problèmes constatés
1. Dans `src/creators_radar/store.rs::summary()` (ligne 253), `followed_video_count` ne filtre pas `AND source_kind<>'discovery_api'`, comptant donc toutes les vidéos de découverte dans le badge de l'onglet **Suivis**. De plus, `discovery_video_count` et `to_study_count` ne filtrent pas `AND is_short=0`, créant un décalage avec les listes par défaut (`includeShorts = false`).
2. Dans `src/creators_radar/store_videos.rs::list_videos()`, la clause `ORDER BY CASE WHEN ?5='discovery' THEN discovery_ratio ELSE outlier_ratio END DESC, published_at_ms DESC` trie l'onglet **Suivis** (`followed`) et **À creuser** (`to_study`) par `outlier_ratio DESC` au lieu de l'ordre chronologique, noyant les vidéos récentes en bas de liste.
3. Dans `store_videos.rs::recompute_creator_outliers()`, une vidéo reclassée `is_short=1` lors de l'enrichissement API v3 conserve son ancien `outlier_ratio`.

### Correction exacte
1. Dans `src/creators_radar/store.rs::summary()` :
   - `followed_video_count` : `WHERE account_id=?1 AND channel_id=?2 AND is_short=0 AND source_kind<>'discovery_api'`
   - `discovery_video_count` : `WHERE account_id=?1 AND channel_id=?2 AND is_short=0 AND source_kind='discovery_api'`
   - `to_study_count` : `WHERE account_id=?1 AND channel_id=?2 AND is_short=0 AND status='to_study'`
2. Dans `src/creators_radar/store_videos.rs::list_videos()`, trier selon l'onglet :
   - `"outliers"` -> `outlier_ratio DESC, published_at_ms DESC, video_id`
   - `"discovery"` -> `discovery_ratio DESC, published_at_ms DESC, video_id`
   - `"to_study"` -> `updated_at_ms DESC, published_at_ms DESC, video_id`
   - `"followed"` -> `published_at_ms DESC, updated_at_ms DESC, video_id`
3. Dans `store_videos.rs::recompute_creator_outliers()`, mettre à jour toutes les vidéos du créateur :
   ```sql
   UPDATE radar_videos
   SET outlier_ratio=CASE WHEN is_short=0 AND ?1>0 THEN view_count*1.0/?1 ELSE 0 END
   WHERE account_id=?2 AND channel_id=?3 AND creator_id=?4
   ```

---

## Correctif 4 (HAUT — Patterns ponctuels `startSec == endSec` & flash/race sur `applyPush`) — `CreatorsVideoPlayerModal.svelte` & `creatorsRadar.svelte.ts`

### Problèmes constatés
1. Dans `CreatorsVideoPlayerModal.svelte::addPattern` (ligne 125), la condition `payload.endSec <= payload.startSec` rejette `endSec === startSec`, en contradiction avec `LOT-N2-SPEC.md` (`end_sec >= start_sec`) et le backend Rust (`store.rs` ligne 433).
2. Dans `resources/ui-v2/src/lib/creatorsRadar.svelte.ts::applyPush(payload)` :
   - Tout événement `creators.updated` déclenche un `loadAll()` qui passe `this.loading = true`, démontant/remplaçant toute la grille vidéo pendant un simple clic `À creuser` ou `Marquer vue`, et doublant les appels réseau après chaque mutation locale.
   - Si un push `creators.updated` provient d'une autre niche que `workspaceHub.activeChannel?.channelId`, `this.summary` est écrasé par la mauvaise niche.

### Correction exacte
1. Dans `CreatorsVideoPlayerModal.svelte::addPattern`, remplacer `payload.endSec <= payload.startSec` par `payload.endSec < payload.startSec`.
2. Dans `creatorsRadar.svelte.ts` :
   - Ajouter `async loadAll(options?: { quiet?: boolean }): Promise<void>` qui ne bascule `this.loading = true` que si `!options?.quiet` (et qui garde la grille montée lors des rafraîchissements en arrière-plan).
   - Dans `applyPush(payload)` : vérifier `const activeId = workspaceHub.activeChannel?.channelId; if (activeId && summary.channelId !== activeId) return;`, mettre à jour `this.summary` et `this.apiKeyConfigured`, puis appeler `void this.loadAll({ quiet: true })` uniquement si aucune synchronisation/chargement n'est déjà en cours (`!this.loading && !this.syncing && !this.discovering`).
   - Dans `updateVideo`, ne pas recharger toute la vue avec un flash ; garder la mise à jour locale optimiste + `summary` reçu par push.

---

## Correctif 5 (MOYEN — Résilience Keyring sur les lectures/RSS hors-ligne + Nouveaux tests unitaires) — `store.rs`, `store_videos.rs` & `tests.rs`

### Correction exacte
1. Dans `src/creators_radar/store.rs::summary()` et `api_key_status()`, utiliser `keyring_store::has_youtube_api_key(&ctx.account_id)` au lieu de `load_youtube_api_key(...)?.is_some()` afin qu'une indisponibilité du Keyring ne casse jamais les lectures de statut ni le mode RSS gratuit.
2. Dans `src/creators_radar/store_videos.rs::sync()`, remplacer `let api_key = keyring_store::load_youtube_api_key(&context.account_id)?;` par une lecture best-effort qui ajoute un avertissement dans `report.warnings` en cas d'erreur Keyring sans bloquer la synchronisation RSS.
3. Dans `src/creators_radar/tests.rs`, ajouter **2 nouveaux tests unitaires** (portant le total `creators_radar` à **11 tests PASS**) :
   - `offline_short_url_sets_is_short_and_default_thumbnail_without_api_key` : appelle `add_video_by_url` avec `https://www.youtube.com/shorts/video000009` + `--title` (sans clé API) et vérifie `is_short == true` et `thumbnail_url == "https://i.ytimg.com/vi/video000009/hqdefault.jpg"`.
   - `summary_excludes_discovery_from_followed_and_orders_followed_chronologically` : insère des vidéos `followed_rss` (récente peu vue + ancienne virale) et une vidéo `discovery_api`, vérifie que `summary().followed_video_count` exclut `discovery_api`, que `list_videos("followed")` renvoie la plus récente en premier, et que `list_videos("outliers")` renvoie la virale en premier.

---

## Revalidation obligatoire après les 5 correctifs

Exécuter séquentiellement (toutes code retour 0) et ajouter la section **`## Revalidation post-audit N2`** dans `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N2-REPORT.md` :

1. Vérification fichiers protégés intacts (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`), tailles en octets, `0 #[allow(dead_code)]`.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop creators_radar --jobs 2 -- --test-threads=1` *(11 passed, 0 failed)*
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2 -- --test-threads=1`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1`
8. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` *(met à jour `target/debug/track-content-desktop.exe` avec N1 + N2)*
9. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests`
