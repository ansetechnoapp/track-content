# LOT-VS1-SPEC — Synchronisation Visuelle Temps Réel, Remplacement/Sync d'Assets, Zéro Cache Obsolète & Mode « ◎ Suivre l'agent »

Date : 2026-12-15  
Plan directeur : `native/track-content-desktop/docs/visual-sync-evolution/MASTER-PLAN.md`  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/visual-sync-evolution/LOT-VS1-REPORT.md`

---

## 0. Fichiers Protégés, Budgets & Garde-fous Absolus

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

### 0.2 Plafonds de Modularité & Hygiène
- Créer le module Rust dédié **`src/editing_studio/composition_asset_sync.rs`** (`<= 18 Ko`) afin que `src/editing_studio/composition.rs` reste confortablement `< 155 Ko` (plafond absolu `204 800` o).
- Créer le store UI v2 dédié **`resources/ui-v2/src/lib/studioLiveSync.svelte.ts`** (`<= 6 Ko`) afin de ne toucher ni `studio.svelte.ts` ni `state.svelte.ts` ni `StudioPreviewStage.svelte`.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`**, **0 `<form>` sous `components/planner/`**, **0 nouvelle couleur hex** (100 % `tokens.css` Clair & Sombre).
- **`svelte-check` à `0 errors and 0 warnings`**, **`cargo clippy --bins --tests -- -D warnings` à `0 warning`**.

---

## 1. Étape 1 — Lien Source Vivant & Synchronisation Atomique des Assets (`composition.rs` + `composition_asset_sync.rs`)

### 1.1 Ajout rétrocompatible de `source_path` sur `CompositionAsset` (`src/editing_studio/composition.rs`)
1. Dans `pub struct CompositionAsset` (autour de la ligne 239), ajouter le champ optionnel rétrocompatible :
   ```rust
   #[serde(default, skip_serializing_if = "Option::is_none")]
   pub source_path: Option<String>,
   ```
   *(Tous les constructeurs existants de `CompositionAsset` dans le crate initialisent `source_path: None` ou le chemin canonique réel.)*
2. Dans `import_composition_asset_with_id_from_store(...)` (autour de la ligne 2816), renseigner :
   ```rust
   source_path: Some(source_path.to_string_lossy().into_owned()),
   ```
3. Déclarer `pub mod composition_asset_sync;` dans `src/editing_studio/mod.rs` et ré-exporter `AssetReplaceReport`, `AssetSyncItem`, `AssetSyncReport`, `replace_composition_asset_from_store`, `sync_composition_assets_from_store`.

### 1.2 Nouveau Module `src/editing_studio/composition_asset_sync.rs` (`<= 18 Ko`)
Implémenter les deux primitives atomiques et testables hors-ligne :

1. **`replace_composition_asset_from_store`** :
   - Paramètres : `store: &mut StudioStore`, `project_id: &str`, `composition_id: &str`, `expected_revision: Option<u64>`, `asset_id: &str`, `new_source_path: &Path`, `expected_sha256: Option<&str>`.
   - Comportement :
     - Charge la composition via `store.list_compositions(project_id)?` et vérifie `expected_revision` si fourni.
     - Vérifie que `asset_id` existe dans `comp.assets` et que `new_source_path` est un fichier lisible (`1 octet ..= 8 Gio`), compatible avec `asset.kind` (Image / Video / Audio).
     - Calcule `source_hash = hash_file(&canonical_source)?` ; si `expected_sha256` est fourni et diffère, retourne une erreur explicite.
     - Sonde les métadonnées (`width`, `height`, `duration_us`, `fps_num`, `fps_den`) avec les mêmes helpers que `import_composition_asset_with_id_from_store`.
     - Écrit atomiquement dans un fichier temporaire `.staging` dans `compositions/<cid>/assets/`, vérifie le SHA-256 du staging, puis remplace la cible `compositions/<cid>/assets/<asset_id>.<new_ext>` (si l'extension change, supprime l'ancien fichier interne après succès ; sous Windows, si `fs::rename` échoue sur cible existante, faire un remplacement propre `staging -> dest` sécurisé sans laisser la cible vide ou corrompue : ex. `fs::copy(&staging, &destination)` + revérification SHA-256 + `fs::remove_file(&staging)`).
     - Si `asset.kind == Audio`, régénère `waveform_path`.
     - Met à jour en place `asset.path`, `asset.sha256`, `asset.name`, `asset.source_path = Some(canonical_source)`, `asset.width`, `asset.height`, `asset.duration_us`, `asset.fps_num`, `asset.fps_den`, `asset.waveform_path` **sans jamais changer `asset_id` ni casser aucun clip référençant cet asset**.
     - Calcule `first_clip_start_us`: le plus petit `start_us` parmi tous les clips (`video_clips`, `image_clips`, `audio_clips`) utilisant `asset_id`.
     - Sauvegarde la composition via `store.save_composition_checked(...)` (incrémente `revision`) et retourne `AssetReplaceReport` (`project_id`, `composition_id`, `revision`, `asset_id`, `name`, `old_sha256`, `new_sha256`, `path`, `source_path`, `changed`, `referencing_clip_count`, `first_clip_start_us`).

2. **`sync_composition_assets_from_store`** :
   - Paramètres : `store: &mut StudioStore`, `project_id: &str`, `composition_id: &str`, `expected_revision: Option<u64>`, `match_by_name: bool`, `dry_run: bool`.
   - Comportement :
     - Charge la composition et le dossier canonique du projet (via `store` / `project_registry` ou `project/<folder_id>/` si présent).
     - Pour chaque `asset` de `comp.assets` :
       1. Résout le fichier source candidat :
          - Priorité 1 : `asset.source_path` (s'il existe sur disque).
          - Priorité 2 (si `match_by_name == true` et `source_path` absent ou introuvable) : recherche insensible à la casse de `asset.name` dans les sous-dossiers médias du projet canonique (`visuals/archives`, `visuals/diagrams`, `visuals/cards`, `visuals`, `audio`, `media`, `sources`). Si exactement **1** fichier correspond, l'utilise comme source ; si `> 1` fichiers portent le même nom, consigne un avertissement `ambiguous_name` et ignore cet asset par sécurité.
       2. Si aucun fichier source n'est trouvé : incrémente `unlinked_count` (non bloquant).
       3. Compare `hash_file(&candidate)` avec `asset.sha256` et vérifie que le fichier interne `asset.path` existe et a le même hash :
          - Si déjà à jour : incrémente `up_to_date_count`.
          - Si différent (ou copie interne manquante) :
            - Si `dry_run == true` : ajoute l'entrée dans `items` avec `status: "would_update"`.
            - Sinon : remplace atomiquement la copie interne, met à jour les champs de `asset` (y compris `source_path`), incrémente `updated_count` et enregistre `first_clip_start_us`.
     - Si `!dry_run && updated_count > 0`, sauvegarde la composition **en une seule transaction SQLite** (`save_composition_checked`, une seule incrémentation de `revision` même pour 87 assets !).
     - Retourne `AssetSyncReport` (`project_id`, `composition_id`, `revision`, `dry_run`, `scanned_count`, `updated_count`, `up_to_date_count`, `unlinked_count`, `warnings`, `first_focus_timecode_us`, `items`).

---

## 2. Étape 2 — Parité CLI, JSON-RPC, Schéma v1 & Registre SSOT

1. **Schéma JSON v1 :**
   - Créer `native/track-content-desktop/schemas/timeline-replace-asset-request.v1.schema.json` (`project_id`, `composition_id`, `expected_revision`, `asset_id`, `source_path`, optionnel `expected_sha256`, `additionalProperties: false`).
   - Enregistrer dans `src/agent_cli/schemas.rs` et `src/ui_bridge/parity_contract_tests.rs`.
2. **CLI (`src/agent_cli/editing_studio/timeline_assets.rs` + routage `src/agent_cli/editing_studio.rs`) :**
   - `editing-studio timeline replace-asset <request.json>` → acquiert un bail `TimelineAll` + checkpoint (comme `timeline edit`), appelle `replace_composition_asset_from_store`, appelle `notify_composition_changed_with_focus(...)` avec `first_clip_start_us` et `"Média remplacé : <name>"`, puis affiche le JSON `AssetReplaceReport`.
   - `editing-studio timeline sync-assets <project-id> <composition-id> [--expected-revision <n>] [--match-by-name] [--dry-run]` → si `!dry_run`, acquiert un bail `TimelineAll` + checkpoint, appelle `sync_composition_assets_from_store`, appelle `notify_composition_changed_with_focus(...)` si `updated_count > 0`, et affiche `AssetSyncReport`.
3. **JSON-RPC (`src/ui_bridge/studio_timeline_ops.rs` + `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.composition.replace_asset` (`projectId`, `compositionId`, `expectedRevision?`, `assetId`, `sourcePath`, `expectedSha256?`) → émet `studio.composition.updated`.
   - `studio.composition.sync_assets` (`projectId`, `compositionId`, `expectedRevision?`, `matchByName?`, `dryRun?`) → émet `studio.composition.updated` si `updatedCount > 0`.
4. **Registre SSOT (`src/agent_registry/catalog_cli_studio.rs` ou fichier catalogue editing-studio approprié) :**
   - Enregistrer `cli.editing_studio.timeline.replace_asset` (RPC `studio.composition.replace_asset`, schéma `timeline-replace-asset-request.v1`) et `cli.editing_studio.timeline.sync_assets` (RPC `studio.composition.sync_assets`).
   - Ajouter `src/editing_studio/composition_asset_sync.rs`, `schemas/timeline-replace-asset-request.v1.schema.json` et `resources/ui-v2/src/lib/studioLiveSync.svelte.ts` dans `src/ui_bridge/parity_contract_tests.rs`.

---

## 3. Étape 3 — Zéro Cache Obsolète sur `/api/media` & Versionnement `mediaUrl`

1. **Serveur HTTP local (`src/ui_bridge/mod.rs` — route `GET /api/media`) :**
   - Lire l'en-tête `If-None-Match` de la requête entrante.
   - Calculer un `ETag` faible déterministe sur `(meta.len(), modified_unix_nanos)` : ex. `W/"{total}-{mtime_ns}"`.
   - Si la requête n'a pas de `Range` et que `If-None-Match` correspond à cet `ETag` : répondre immédiatement **`HTTP/1.1 304 Not Modified`** avec `ETag` + `Cache-Control: no-cache` + `Access-Control-Allow-Origin: *` (sans relire le fichier sur disque).
   - Sur toutes les réponses `200 OK` et `206 Partial Content` de `/api/media` : remplacer `Cache-Control: private, max-age=300` par **`Cache-Control: no-cache`** et inclure **`ETag: {etag}`**.
   - *(Ne pas toucher aux headers `immutable` des bundles JS/CSS Vite.)*
2. **Client `bridge.mediaUrl` (`resources/ui-v2/src/lib/ipc.ts`) :**
   - Étendre la signature de manière 100 % rétrocompatible :
     ```ts
     mediaUrl(localPath: string, cacheKey?: string | number | null): string
     ```
   - Si `cacheKey` est défini et non vide, ajouter `&v=${encodeURIComponent(String(cacheKey))}` à l'URL `/api/media`.
3. **Propagation du `cacheKey` dans les vues visuelles Studio (0 modification dans `StudioPreviewStage.svelte` !) :**
   - **`PreviewCanvasLayers.svelte`** : résoudre une petite helper `assetCacheKey(path)` qui cherche `asset.sha256?.slice(0, 12)` dans `comp?.assets` (repli `comp?.revision`), et la passer à `bridge.mediaUrl(primaryVisual.path, ...)` et `bridge.mediaUrl(layer.path, ...)`.
   - **`TabMedia.svelte`** : passer `asset.sha256?.slice(0, 12)` pour les assets de la composition (et `comp?.revision` si absent).
   - **`TimelineTracksArea.svelte`** : passer `asset?.sha256?.slice(0, 12) ?? comp?.revision` à `bridge.mediaUrl(assetPath, ...)`.
   - **`StudioVisualsView.svelte` & `VisualsTimeline.svelte`** : passer `asset?.sha256?.slice(0, 12) ?? comp?.revision` là où l'asset composition est rendu.

---

## 4. Étape 4 — Push Temps Réel Enrichi & Mode « ◎ Suivre l'agent » dans le Studio

### 4.1 Push Enrichi (`src/ui_bridge/cli_notify.rs` + `src/ui_bridge/mod.rs` + `src/agent_cli/editing_studio/timeline.rs`)
1. Dans `src/ui_bridge/cli_notify.rs` :
   - Ajouter :
     ```rust
     pub(crate) fn notify_composition_changed_with_focus(
         project_id: &str,
         composition_id: &str,
         revision: u64,
         deleted: bool,
         focus_timecode_us: Option<i64>,
         summary: Option<&str>,
         agent_label: Option<&str>,
     )
     ```
   - Faire déléguer `notify_composition_changed(...)` vers elle avec `(None, None, None)`.
2. Dans `src/ui_bridge/mod.rs` (handler `POST /api/internal/notify`, autour de la ligne 608) :
   - Lors du broadcast `studio.composition.updated`, transmettre aussi `focusTimecodeUs`, `summary` et `agentLabel` lorsqu'ils sont présents dans le payload interne (tout en gardant `projectId`, `composition`, `source: "cli"` intacts pour 100 % de compatibilité avec `studio.svelte.ts`).
3. Dans `src/agent_cli/editing_studio/timeline.rs` (`edit`) et `timeline_assets.rs` (`replace_asset`, `sync_assets`) :
   - Après `save_composition_checked`, appeler `notify_composition_changed_with_focus(...)` avec le premier timecode modifié (ex. `start_us` du premier clip ajouté/édité/remplacé), un résumé concis (`"Timeline mise à jour"`, `"Média remplacé"`, `"N média(s) synchronisé(s)"`) et le label d'agent (`resolve_cli_owner` ou `"Agent Studio"`).

### 4.2 Store `resources/ui-v2/src/lib/studioLiveSync.svelte.ts` (`<= 6 Ko`) & Affichage dans le Studio
**Zéro octet modifié dans `studio.svelte.ts`, `state.svelte.ts` et `StudioPreviewStage.svelte`.**
1. Créer `resources/ui-v2/src/lib/studioLiveSync.svelte.ts` :
   - S'abonne une fois à `bridge.onEvent((event, payload) => ...)`.
   - État réactif Svelte 5 :
     - `followAgent = $state(true)`
     - `pausedByUser = $state(false)`
     - `lastActivity = $state<StudioAgentActivity | null>(null)` (`projectId`, `compositionId`, `revision`, `agentLabel`, `summary`, `focusTimecodeUs`, `atMs`)
   - Sur `event === 'studio.composition.updated'` quand `payload.source === 'cli'` :
     - Si le projet/composition correspond au contexte actif (`studio.activeComp?.composition_id === compId` ou `app.activeProject.projectId === projectId`) :
       - Enregistre `lastActivity` (avec timer de masquage doux après `8 000 ms`).
       - Si `this.followAgent && !this.pausedByUser && !studio.playing && typeof focusTimecodeUs === 'number' && Number.isFinite(focusTimecodeUs) && focusTimecodeUs >= 0`, appelle `studio.seek(Math.round(focusTimecodeUs))` (après un micro-délai `80 ms` pour laisser `studio.svelte.ts` appliquer la nouvelle révision).
   - Méthodes : `toggleFollow()`, `pauseByUser()`, `resumeFollow()`, `jumpToLastActivity()`.
2. Dans **`resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte`** :
   - Quand `!compactMode`, afficher une pilule discrète **`◎ Suivre l’agent`** (classe `.stage-follow-btn`, active en `--accent-soft` / `--accent` quand `studioLiveSync.isActivelyFollowing`, état pause ambre discret si `pausedByUser` avec activité récente, 1-clic pour basculer).
3. Dans **`resources/ui-v2/src/components/studio/StudioMontageView.svelte`** :
   - Lorsqu'une activité agent récente existe pour la composition active (`studioLiveSync.recentActivityForActiveComp`), afficher une barre fine non bloquante (`role="status"`) en haut de l'îlot aperçu :
     `⚡ {activity.agentLabel} · {activity.summary} (rév. {activity.revision})` + bouton discret *Voir ce passage* (si `focusTimecodeUs !== null`) + `×`.
   - Utiliser exclusivement des variables `tokens.css` (`--bg-surface`, `--accent-soft`, `--accent`, `--separator`, `--text-primary`).

---

## 5. Étape 5 — Tests Hors-Ligne, Portes de Validation & Synchronisation Réelle d'EP01 ASML

### 5.1 Tests unitaires hors-ligne exigés
Ajouter au moins **6 tests déterministes hors-ligne** (0 réseau, 0 spawn non protégé) :
1. `replace_composition_asset_updates_bytes_hash_and_preserves_clip_links` (`composition_asset_sync.rs`) : vérifie le remplacement d'un PNG par un autre PNG (taille/dimensions/SHA-256 mis à jour, `asset_id` et `image_clips` intacts, `revision` incrémentée).
2. `sync_composition_assets_detects_modified_source_path_and_supports_dry_run` (`composition_asset_sync.rs`) : vérifie `dry_run: true` (aucune écriture, `would_update`), puis `dry_run: false` (copie interne actualisée, second appel idempotent `updated_count == 0`).
3. `sync_composition_assets_matches_by_name_for_legacy_assets_without_source_path` (`composition_asset_sync.rs`) : vérifie le rattrapage des compositions créées avant VS1 (comme EP01 ASML) via `--match-by-name`, et le refus sécurisé en cas de doublon ambigu.
4. `api_media_returns_no_cache_etag_and_304_on_if_none_match` (`src/ui_bridge/mod.rs::tests`) : démarre `UiBridgeServer::start_ephemeral()`, requête `GET /api/media?path=...` → vérifie `200 OK`, `Cache-Control: no-cache`, présence d'`ETag`, puis renvoie `If-None-Match: <etag>` → vérifie `304 Not Modified`, puis modifie le fichier sur disque et vérifie que le même `If-None-Match` renvoie `200 OK` avec un nouvel `ETag` et les nouveaux octets !

### 5.2 Portes de Validation Séquentielles (`--jobs 2`)
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error, 0 warning**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 composition_asset_sync -- --test-threads=1`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 ui_bridge -- --test-threads=1`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas -- --test-threads=1`
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**
10. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0** *(rappel : fermer toute fenêtre `track-content-desktop.exe` avant le link)*.

### 5.3 Validation Réelle Immédiate sur EP01 ASML (`00000017`)
Une fois le binaire debug compilé (Porte 10) :
1. Exécuter à blanc :
   ```text
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio timeline sync-assets projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917 --match-by-name --dry-run
   ```
   Vérifier qu'il détecte bien les **87 visuels retouchés** (`s001.png`..`s087.png`).
2. Exécuter la synchronisation réelle :
   ```text
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio timeline sync-assets projet-495c77b5-9bb0-400f-a755-23a2c328536b 1d522a55-9f88-4975-a2a2-df9bc4761917 --match-by-name
   ```
   Vérifier `updated_count == 87` (et `0` clip cassé, `editing-studio text-audio check` à `0` erreur, piste `Script` toujours `visible: false`, étape 16 toujours `waiting_human`).
3. Rédiger le compte-rendu complet dans `native/track-content-desktop/docs/visual-sync-evolution/LOT-VS1-REPORT.md` (tailles exactes de tous les fichiers touchés, preuve 0 fichier protégé modifié, résultats des 10 portes et sortie exacte de `sync-assets` sur EP01 ASML).
