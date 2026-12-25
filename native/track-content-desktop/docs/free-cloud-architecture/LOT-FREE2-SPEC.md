# LOT-FREE2-SPEC — Coffre d'Actifs Cloud 0 € (`asset_vault/`), Cache Local LRU SHA-256, Réhydratation `StudioCatalog` & Sauvegarde SQLite Backblaze B2

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-25  
**Socle vérifié :** `main @ b8b1ecb3` (arbre propre, Lot FREE-1 commité).  
**Plan parent :** `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE2-REPORT.md`

---

## 0. Inventaire exact & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock` *(0 nouvelle dépendance — `reqwest = "=0.12.24"` blocking/json/rustls-tls, `sha2`, `keyring`, `base64`, `rusqlite` avec `backup`, `serde_json`, `url`, `uuid`, `time` sont déjà présents)*
- `native/track-content-desktop/src/storage/` *(aucun ajout — `b2_backup.rs` utilise `crate::storage::Database::open()?` et `rusqlite::backup::Backup` directement)*
- `native/track-content-desktop/src/editing_studio/cloud_stt/*` *(Lot FREE-1 figé et commité)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` o) ; chaque nouveau module sous `src/editing_studio/asset_vault/` **< 24 000 o**.
- `src/editing_studio/catalog.rs` (24 819 o) **< 32 000 o** ; `src/editing_studio/catalog_sources.rs` (21 571 o) **< 28 000 o**.
- **0 fichier UI v2 > 45 Ko** (`46 080` o) ; `StudioVaultPanel.svelte` **< 20 000 o** ; `studioVault.svelte.ts` **< 12 000 o** ; `StudioCatalogBrowser.svelte` reste **< 32 000 o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** brut (`background_command` uniquement si lecture `reg` HKCU), **0 appel réseau** dans `cargo test`, **0 couleur hex/rgba codée en dur** dans les nouveaux styles Svelte (`100 %` `tokens.css` Clair & Sombre).

### Nouveaux fichiers à créer (12 fichiers)
1. `native/track-content-desktop/src/editing_studio/asset_vault/mod.rs` — Types publics, orchestration du coffre (`vault_status`, `vault_apply_config`, `vault_sync_manifest`, `vault_prefetch_asset`, `vault_materialize_asset`, `vault_prune_cache`, `vault_backup_sqlite`), persistance légère des préférences non secrètes (`vault-settings.json` : `manifestUrl`, `maxCacheBytes`).
2. `native/track-content-desktop/src/editing_studio/asset_vault/keyring.rs` — Coffre-fort Windows Keyring (`TrackContentDesktop`) pour :
   - Hugging Face : `hf-token:default` (repli `HF_TOKEN`)
   - GitHub (optionnel pour releases privées) : `gh-token:default` (repli `GITHUB_TOKEN`, puis `GH_TOKEN`)
   - Backblaze B2 : `b2-key-id:default` (`B2_KEY_ID`), `b2-app-key:default` (`B2_APP_KEY`), `b2-bucket-id:default` (`B2_BUCKET_ID`)
   Validation stricte ASCII sans contrôle/espace, `VaultCredentials` sans `Debug` ni `Serialize`, masquage `4…4`.
3. `native/track-content-desktop/src/editing_studio/asset_vault/manifest.rs` — Contrat JSON `catalog-index.v1.json` (`VaultManifest`, `VaultAssetEntry`, `VaultAssetSource`), validation stricte (`slug`, `sha256` 64 hex minuscules, `size_bytes > 0`, `extension` alphanumérique courte, domaine `CatalogDomain` valide, rejet traversée `..`), constructeur d'URLs distantes (**Hugging Face Buckets** `resolve`, **Hugging Face Datasets** `resolve`, **GitHub Releases** public & API privé) et lecture/écriture atomique dans `<desktop_data>/editing-studio/asset-vault/catalog-index.v1.json`.
4. `native/track-content-desktop/src/editing_studio/asset_vault/cache.rs` — Cache local **adressé par empreinte SHA-256** (`<desktop_data>/editing-studio/asset-vault/cache/<sha256>.<ext>` + index atomique `cache-index.json`), budget LRU par défaut **2 Gio (`2_147_483_648` o)**, `touch()` à chaque lecture/application, détection des SHA-256 **épinglés** par les compositions existantes, éviction LRU déterministe (`prune`) préservant les actifs épinglés (sauf `include_pinned: true`) et nettoyage des `.part` orphelins > 24 h.
5. `native/track-content-desktop/src/editing_studio/asset_vault/downloader.rs` — Téléchargeur HTTP résilient (`reqwest::blocking::Client`, timeout 120 s) avec :
   - liste blanche d'hôtes gratuits (`assert_allowed_free_vault_host`) renvoyant `BILLING_REQUIRED_BLOCKED` sur tout hôte S3/R2/GCS/Azure payant non autorisé,
   - reprise sur coupure **HTTP `Range: bytes=<offset>-`** via fichier `.part` (`206 Partial Content` → ajout, `200 OK` → réécriture depuis 0, `416` → vérification taille/SHA-256 sinon reprise à 0),
   - calcul incrémental **SHA-256** (`sha2::Sha256`) par blocs de 64 Kio, plafond dur par actif (`512 Mio` par défaut), vérification stricte `actual_sha256 == expected_sha256` avant renommage atomique `.part` → `<sha256>.<ext>`, suppression du `.part` corrompu en cas d'écart,
   - zéro fuite de jeton dans les erreurs (`error.without_url()` + masquage des secrets).
6. `native/track-content-desktop/src/editing_studio/asset_vault/b2_backup.rs` — Sauvegarde SQLite WAL-safe vers **Backblaze B2** (10 Go gratuits sans carte, API Class A/B/C gratuites) :
   - implémentation pure Rust **RFC 3174 SHA-1** (`pub fn sha1_hex(data: &[u8]) -> String`, ~55 lignes, 0 dépendance Cargo) pour l'en-tête d'intégrité `X-Bz-Content-Sha1`,
   - snapshot WAL-safe de `track-content.db` via `rusqlite::backup::Backup` + contrôle `PRAGMA integrity_check == "ok"` dans un dossier temporaire RAII,
   - mode **`dry_run`** hors-ligne (crée et vérifie le snapshot local, calcule taille + SHA-1 + SHA-256, vérifie la configuration B2 et retourne le plan exact sans appel réseau),
   - envoi réel Native API v3 (`b2_authorize_account` → `b2_get_upload_url` → `b2_upload_file` avec `X-Bz-File-Name` encodé en pourcentage, `Content-Type: application/x-sqlite3`, `X-Bz-Content-Sha1`, `X-Bz-Info-sha256`), plafond de sécurité gratuit (rejet préventif si fichier > 512 Mio) et détection propre de `cap_exceeded` (HTTP 403).
7. `native/track-content-desktop/src/editing_studio/asset_vault/tests.rs` — **≥ 14 tests unitaires 100 % hors-ligne** (0 appel réseau, 0 écriture Keyring réel).
8. `native/track-content-desktop/src/agent_cli/editing_studio/vault.rs` — Commandes CLI `editing-studio vault <status|config|sync|prefetch|prune|backup>`.
9. `native/track-content-desktop/src/ui_bridge/studio_vault.rs` — 6 handlers RPC `studio.vault.{status,config,sync,prefetch,prune,backup}` avec mappage `"billing_required_blocked"`.
10. `native/track-content-desktop/schemas/studio-vault-request.v1.schema.json` — Schéma JSON v1 strict (`"additionalProperties": false`).
11. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioVault.svelte.ts` — Store Svelte 5 réactif pour le coffre d'actifs et le cache LRU.
12. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioVaultPanel.svelte` — Panneau compact pliable (100 % `tokens.css` Clair & Sombre) affichant la jauge du cache LRU, les actions 1-clic (Synchroniser, Purger, Sauvegarder B2) et le tiroir Keyring Windows (HF, GitHub, B2).

### Fichiers existants à modifier (10 fichiers vérifiés sur `HEAD b8b1ecb3`)
1. `native/track-content-desktop/src/editing_studio/mod.rs` — Déclarer `pub mod asset_vault;`.
2. `native/track-content-desktop/src/editing_studio/catalog_sources.rs` — Ajouter `collect_vault_assets(favorites)` pour exposer les entrées du manifeste local `catalog-index.v1.json` dans `StudioCatalog` (0 appel réseau pendant `catalog search`) avec leur statut `vaultCached`, `vaultSizeBytes`, `vaultProvider` dans `preview_style`.
3. `native/track-content-desktop/src/editing_studio/catalog.rs` — Dans `apply_catalog_item_to_composition`, prendre en charge les identifiants `vault:<slug>` (réhydratation transparente depuis le cache ou téléchargement à la demande + contrôle SHA-256 + insertion audio/média dans la composition) ; intégrer `collect_vault_assets` dans la recherche sans doublon d'ID.
4. `native/track-content-desktop/src/agent_cli/editing_studio.rs` (ou module parent de `agent_cli/editing_studio/catalog.rs`) et `native/track-content-desktop/src/agent_cli/mod.rs` — Déclarer `pub mod vault;` et router `["editing-studio", "vault", rest @ ..] => editing_studio::vault::handle_vault_cli(rest)`.
5. `native/track-content-desktop/src/agent_cli/schemas.rs` — Enregistrer `schema!("studio-vault-request.v1.schema.json")`.
6. `native/track-content-desktop/src/ui_bridge/mod.rs` et `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` — Déclarer `pub mod studio_vault;` et dispatcher `m if m.starts_with("studio.vault.") => studio_vault::dispatch(m, pid, params, events)`.
7. `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` — Enregistrer les **6** commandes `cli.editing_studio.vault.{status,config,sync,prefetch,prune,backup}` avec leurs 6 équivalents RPC 1:1 `studio.vault.*` et le schéma `studio-vault-request.v1.schema.json`.
8. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` — Enregistrer les nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioCatalogBrowser.svelte` — Monter `<StudioVaultPanel />` de manière compacte et afficher un badge discret (`En cache` / `Cloud 0 €`) sur les items `vault:*` (`item.id.startsWith('vault:')`).
10. `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md` *(mis à jour dans le rapport final si nécessaire)*.

---

## Étape 1 — Manifeste Léger `catalog-index.v1.json` & URLs Sans Carte (`asset_vault/manifest.rs`)

### 1.1 Schéma du manifeste (`schemaVersion: 1`)
```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum VaultAssetSource {
    /// Hugging Face Private Storage Bucket (100 Go gratuits) :
    /// https://huggingface.co/buckets/{owner}/{bucket}/resolve/{path}
    HfBucket {
        owner: String,
        bucket: String,
        path: String,
    },
    /// Hugging Face Private Dataset (repli 100 Go gratuits) :
    /// https://huggingface.co/datasets/{owner}/{repo}/resolve/{revision}/{path}
    HfDataset {
        owner: String,
        repo: String,
        #[serde(default = "default_revision")]
        revision: String,
        path: String,
    },
    /// GitHub Releases (packs immuables < 2 Gio, public direct ou privé via API)
    GithubRelease {
        owner: String,
        repo: String,
        tag: String,
        asset_name: String,
        #[serde(default)]
        asset_id: Option<u64>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultAssetEntry {
    pub slug: String,            // alphanum + '_' + '-', 2..=80 chars -> catalog id "vault:{slug}"
    pub domain: String,          // CatalogDomain::as_str() ("audio_sfx", "effects", "filters_worlds", "templates", ...)
    pub category: String,
    pub title: String,
    pub subtitle: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default = "default_license")]
    pub license: String,         // ex. "cc0_vault"
    pub sha256: String,          // exactement 64 caractères hexadécimaux minuscules
    pub size_bytes: u64,         // > 0 et <= MAX_VAULT_ASSET_BYTES (512 Mio)
    pub extension: String,       // ex. "wav", "mp3", "ogg", "png", "webp", "cube", "json", "mp4"
    pub source: VaultAssetSource,
    #[serde(default)]
    pub preview_style: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultManifest {
    pub schema_version: u32,     // doit être 1
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub assets: Vec<VaultAssetEntry>,
}
```

### 1.2 Validation & construction d'URL sécurisée
- `validate_manifest(&manifest)`:
  - vérifie `schema_version == 1`, unicité des `slug`, format `slug` (`[a-z0-9_-]{2,80}`), `sha256` exactement 64 hex minuscules, `size_bytes` dans `1..=MAX_VAULT_ASSET_BYTES`, `extension` ASCII alphanumérique `1..=10` chars (sans point), `domain` dans les 8 domaines reconnus de `CatalogDomain`, et **rejet strict** de toute traversée de chemin (`..`, `\`, segment vide, `/` en tête, contrôle ASCII) dans `owner`, `bucket`, `repo`, `tag`, `path`, `asset_name`.
- `resolve_download_target(&source, has_github_token) -> Result<DownloadTarget, String>`:
  - `HfBucket` → `https://huggingface.co/buckets/{owner}/{bucket}/resolve/{encoded_path}` (auth `Bearer <HF_TOKEN>` si présent)
  - `HfDataset` → `https://huggingface.co/datasets/{owner}/{repo}/resolve/{revision}/{encoded_path}` (auth `Bearer <HF_TOKEN>` si présent)
  - `GithubRelease` :
    - si `asset_id.is_some()` ET `has_github_token` → `https://api.github.com/repos/{owner}/{repo}/releases/assets/{asset_id}` avec en-tête `Accept: application/octet-stream`, `User-Agent: TrackContentDesktop`, `Authorization: Bearer <GH_TOKEN>`
    - sinon → `https://github.com/{owner}/{repo}/releases/download/{tag}/{encoded_asset_name}` avec `User-Agent: TrackContentDesktop`.

---

## Étape 2 — Garde-fou 0 € `BILLING_REQUIRED_BLOCKED` & Téléchargeur HTTP `Range` (`asset_vault/downloader.rs`)

1. **Liste blanche d'hôtes gratuits sans carte (`pub fn assert_allowed_free_vault_host(raw_url: &str) -> Result<url::Url, String>`) :**
   - Exige `https` strict (refuse `http://`, `file://`, identifiants embarqués dans l'URL).
   - Hôtes autorisés :
     - `huggingface.co`, `hf.co`, `*.hf.co`, `*.huggingface.co` (et redirection CDN CloudFront/Xet issue d'une URL HF validée)
     - `github.com`, `api.github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`, `raw.githubusercontent.com`
     - `api.backblazeb2.com`, `*.backblazeb2.com`
   - Tout hôte connu payant ou exigeant une carte bancaire (`*.r2.cloudflarestorage.com`, `*.amazonaws.com` en URL racine saisie par l'utilisateur, `*.storage.googleapis.com`, `*.blob.core.windows.net`, `*.storjshare.io`) retourne immédiatement :
     `Err("BILLING_REQUIRED_BLOCKED: Hôte '{host}' non autorisé en mode Coffre Cloud 0 € sans carte. Utilisez Hugging Face, GitHub Releases ou Backblaze B2.")`.
   - Tout autre hôte inconnu en URL de manifeste ou d'actif retourne une erreur explicite (`"Hôte non reconnu pour le Coffre Cloud 0 € : {host}"`).
   - *Note redirections HTTP 302 :* Hugging Face (`resolve`) et GitHub Releases redirigent vers des URLs signées CDN (`cloudfront.net` / `cas-bridge.xethub.hf.co` / `release-assets.githubusercontent.com`). Le contrôle `assert_allowed_free_vault_host` s'applique sur **l'URL source construite / saisie** avant la requête ; utiliser une politique `reqwest::redirect::Policy::custom` qui **supprime l'en-tête `Authorization` lors d'un changement d'hôte** (afin de ne jamais envoyer le jeton HF/GitHub au CDN tiers) et plafonne à 5 redirections HTTPS.

2. **Téléchargement résilient avec reprise `Range` et contrôle SHA-256 (`download_verified_with_resume`) :**
   - Écrit dans `<cache_dir>/<sha256>.part`.
   - Si `.part` existe déjà avec taille `existing_len` :
     - si `existing_len == expected_size` → vérifie directement le SHA-256 ; si valide, renomme atomiquement en `<sha256>.<ext>` (0 octet retéléchargé) ; sinon supprime `.part` et repart à 0.
     - si `existing_len > expected_size` → supprime `.part` et repart à 0.
     - si `0 < existing_len < expected_size` → envoie `Range: bytes={existing_len}-`.
   - Traitement de la réponse :
     - `206 Partial Content` : ouvre `.part` en `append` et écrit les octets reçus en respectant le plafond `expected_size` (arrête immédiatement si le flux dépasse `expected_size`).
     - `200 OK` : recrée `.part` depuis 0 et écrit le flux complet.
     - `416 Range Not Satisfiable` : supprime `.part` et tente 1 seul repli complet depuis 0.
     - `401 | 403` : message actionnable sans secret (`"Accès refusé (HTTP {status}) : vérifiez votre jeton dans Clés Coffre Cloud."`).
   - Après fin de flux : recalcule le SHA-256 sur `.part` (lecture par blocs 64 Kio) ; si `actual != expected_sha256`, **supprime `.part`** et retourne une erreur explicite ; sinon renomme atomiquement `.part` → `<sha256>.<ext>`.

---

## Étape 3 — Cache Local LRU SHA-256 avec Épinglage Projet (`asset_vault/cache.rs`)

1. **Emplacement :** `<desktop_data>/editing-studio/asset-vault/cache/` (et `cache-index.json` dans le dossier parent `asset-vault/`). En tests : `VaultCacheStore::open_at(temp_dir)`.
2. **Structure `CacheIndexEntry` :**
   ```rust
   #[derive(Debug, Clone, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct CacheIndexEntry {
       pub sha256: String,
       pub slug: String,
       pub extension: String,
       pub size_bytes: u64,
       pub downloaded_at_epoch_sec: i64,
       pub last_accessed_epoch_sec: i64,
   }
   ```
3. **Invariant « Supprimer et Re-télécharger sur n'importe quel projet » :**
   - Un fichier actif est partagé entre tous les projets par son `sha256` : `<cache>/<sha256>.<ext>`.
   - Avant de retourner un chemin local (`get_cached_path(sha256, ext)`), vérifie que le fichier existe toujours sur disque (`is_file()`) ; s'il a été supprimé manuellement par l'utilisateur ou purgé par LRU, `get_cached_path` nettoie l'entrée obsolète et retourne `None` → l'appelant le re-télécharge automatiquement à la volée.
   - `collect_pinned_sha256s()` inspecte les compositions existantes dans `StudioStore` (chemins `comp.assets[*].path` pointant dans `<cache>/<sha256>.<ext>`) pour extraire l'ensemble des empreintes SHA-256 activement utilisées par un projet.
   - `prune(max_bytes, pinned, include_pinned, dry_run, now_epoch_sec)`:
     - Réconcilie d'abord l'index avec les fichiers réellement présents sur disque.
     - Supprime (hors `dry_run`) les `.part` orphelins dont la date de modification date de plus de 24 h.
     - Tant que `total_bytes > max_bytes`, trie les candidats éligibles (`!pinned.contains(&entry.sha256) || include_pinned`) par `last_accessed_epoch_sec` croissant (puis `sha256` pour le déterminisme) et évince jusqu'à repasser sous `max_bytes`.
     - Retourne `VaultPruneResult` (`dryRun`, `beforeBytes`, `afterBytes`, `freedBytes`, `evictedCount`, `pinnedSkippedCount`, `orphansRemoved`).

---

## Étape 4 — Sauvegarde SQLite WAL-Safe sur Backblaze B2 (`asset_vault/b2_backup.rs`)

1. **SHA-1 pur Rust (`pub fn sha1_hex(data: &[u8]) -> String`) :**
   - Implémentation compacte et standard RFC 3174 (~55 lignes, zéro crate externe), testée contre les vecteurs officiels (`""`, `"abc"`, `"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"`).
2. **Snapshot WAL-safe local :**
   - Ouvre `crate::storage::Database::open()?` (en tests : `backup_sqlite_from_conn(&conn, ...)`), réalise une copie propre via `rusqlite::backup::Backup::new(&conn, &mut dst)` dans un dossier temporaire RAII (`TempDirCleanup`), exécute `PRAGMA integrity_check` (`== "ok"`), lit la taille, le SHA-256 (`sha2`) et le SHA-1 (`sha1_hex`).
   - Refuse préventivement si la base dépasse **512 Mio** (rappel de lancer `storage compact` d'abord pour respecter les plafonds gratuits 10 Go / 1 Go/jour de B2).
3. **Mode `dry_run: true` vs envoi réel :**
   - En `dry_run: true` : **0 appel réseau**, retourne `ok: true`, `dryRun: true`, `fileName` (`backups/track-content-YYYYMMDD-HHMMSS.sqlite`), `sizeBytes`, `sha256`, `sha1`, `b2Configured: bool`.
   - En `dry_run: false` :
     1. Exige `B2_KEY_ID`, `B2_APP_KEY`, `B2_BUCKET_ID` (via Keyring/env).
     2. `GET https://api.backblazeb2.com/b2api/v3/b2_authorize_account` avec `Authorization: Basic base64("{key_id}:{app_key}")` → lit `apiInfo.storageApi.apiUrl` (repli racine `apiUrl` v2/v3) et `authorizationToken`.
     3. `GET {apiUrl}/b2api/v3/b2_get_upload_url?bucketId={bucketId}` avec `Authorization: {authToken}` → lit `uploadUrl` et `authorizationToken`.
     4. `POST {uploadUrl}` avec `Authorization: {uploadAuthToken}`, `X-Bz-File-Name: {percent_encoded_name}`, `Content-Type: application/x-sqlite3`, `X-Bz-Content-Sha1: {sha1}`, `X-Bz-Info-sha256: {sha256}` et les octets du snapshot.
     5. Si HTTP 403 avec code `cap_exceeded` / `storage_cap_exceeded` / `transaction_cap_exceeded` : retourne un message clair expliquant que le plafond dur gratuit Backblaze B2 protège contre toute facturation.

---

## Étape 5 — Branchement `StudioCatalog`, Parité CLI / RPC / Schéma / SSOT & UI v2

### 5.1 Intégration `StudioCatalog` (`catalog_sources.rs` & `catalog.rs`)
1. `collect_vault_assets(favorites: &HashSet<String>) -> Vec<StudioCatalogItem>` dans `catalog_sources.rs` :
   - Lit le manifeste local `catalog-index.v1.json` (s'il est absent, retourne `Vec::new()` silencieusement — **0 appel réseau**).
   - Vérifie l'état local dans le cache (`is_cached(sha256, ext)`) et produit des `StudioCatalogItem` avec `id: format!("vault:{}", entry.slug)` et `preview_style` enrichi de `{ "vaultCached": cached, "vaultSizeBytes": entry.size_bytes, "vaultProvider": provider_str, "vaultSha256": entry.sha256 }`.
2. Dans `catalog.rs::apply_catalog_item_to_composition` :
   - Si `item_id.starts_with("vault:")` : appelle `asset_vault::materialize_asset_by_slug(slug)?` (retourne le chemin local en cache ou le télécharge + vérifie SHA-256 à la volée).
   - Selon le domaine de l'entrée :
     - `audio_sfx` → insère un `AudioClip` (kind `Sfx`) référençant le chemin du cache local dans la composition (crée/réutilise l'asset dans `comp.assets` + piste SFX, exactement comme `sfx_pack.rs`).
     - autres domaines média (`effects` / `filters_worlds` / `templates`) → pour les fichiers image/vidéo (`.png`, `.jpg`, `.webp`, `.mp4`, `.mov`), enregistre l'asset dans `comp.assets` (et pour les autres extensions comme `.cube`/`.json`, retourne le chemin matérialisé prêt à l'emploi sans casser la composition).

### 5.2 Parité 100 % CLI / JSON-RPC / Schéma / SSOT (6 commandes 1:1)
- **Schéma JSON v1 (`schemas/studio-vault-request.v1.schema.json`, `"additionalProperties": false`, enregistré dans `src/agent_cli/schemas.rs`) :**
  Propriétés : `projectId`, `provider` (`enum: ["hf", "github", "b2"]`), `token`, `keyId`, `appKey`, `bucketId`, `manifestUrl`, `manifestPath`, `maxCacheMb` (`integer`, 64..=51200), `itemId`, `slug`, `includePinned`, `dryRun`, `delete`.
- **6 paires 1:1 CLI ↔ RPC ↔ `agent_registry` (`catalog_cli_studio_ext.rs`) :**
  1. `editing-studio vault status [--project <id>]` ↔ `studio.vault.status` (`cli.editing_studio.vault.status`, `R::Read`)
  2. `editing-studio vault config [--provider <hf|github|b2>] [--token <t>] [--key-id <id>] [--app-key <k>] [--bucket-id <id>] [--manifest-url <url>] [--max-cache-mb <n>] [--delete]` ↔ `studio.vault.config` (`cli.editing_studio.vault.config`, `R::Write`)
  3. `editing-studio vault sync [--manifest-url <url>] [--manifest-path <path>]` ↔ `studio.vault.sync` (`cli.editing_studio.vault.sync`, `R::Write`)
  4. `editing-studio vault prefetch --id <vault:slug|slug> [--project <id>]` ↔ `studio.vault.prefetch` (`cli.editing_studio.vault.prefetch`, `R::Write`)
  5. `editing-studio vault prune [--max-cache-mb <n>] [--include-pinned] [--dry-run]` ↔ `studio.vault.prune` (`cli.editing_studio.vault.prune`, `R::Write`)
  6. `editing-studio vault backup [--dry-run]` ↔ `studio.vault.backup` (`cli.editing_studio.vault.backup`, `R::Write`)

### 5.3 Interface UI v2 (`studioVault.svelte.ts` + `StudioVaultPanel.svelte` + `StudioCatalogBrowser.svelte`)
1. **`StudioVaultPanel.svelte` (< 20 Ko, 100 % `tokens.css` Clair & Sombre, 0 couleur en dur) :**
   - En-tête compact affichant : `Coffre Cloud 0 €` + jauge d'occupation du cache (`X Mo / Y Go · N actifs · P épinglés`) + 3 boutons discrets (`Sync`, `Purger`, `Backup B2`).
   - Section pliable `<details>` **Clés & Paramètres Coffre 0 € (Keyring Windows)** :
     - Statut masqué (`4…4`) des 3 fournisseurs : **Hugging Face (100 Go privés)**, **GitHub Releases (optionnel)**, **Backblaze B2 (10 Go backups)**.
     - Champs `type="password"` (`autocomplete="off"`) + boutons `Enregistrer` / `Effacer`, champ `URL du manifeste catalog-index.v1.json` et limite cache (Mo).
2. **`StudioCatalogBrowser.svelte` :**
   - Monte `<StudioVaultPanel />` en haut/bas du panneau catalogue.
   - Sur chaque carte d'item dont `item.id.startsWith('vault:')`, affiche un badge discret `En cache` (`--success`) ou `Cloud 0 €` (`--accent`) d'après `item.previewStyle?.vaultCached`.

---

## Étape 6 — Tests Unitaires Obligatoires (≥ 14 Tests 100 % Hors-Ligne) & Passe Unique de Validation

### 6.1 Tests unitaires dans `src/editing_studio/asset_vault/tests.rs` (0 appel réseau)
1. `manifest_validates_hf_bucket_hf_dataset_and_github_release_urls`
2. `manifest_rejects_path_traversal_bad_sha256_and_duplicate_slugs`
3. `host_whitelist_allows_free_providers_and_blocks_paid_s3_r2_with_billing_code`
4. `cache_lru_evicts_oldest_unpinned_and_protects_pinned_assets`
5. `cache_missing_file_on_disk_triggers_rehydration_cleanly`
6. `cache_prune_removes_stale_orphan_part_files_and_supports_dry_run`
7. `sha256_streaming_verifier_accepts_valid_and_deletes_corrupted_part`
8. `range_resume_state_machine_handles_206_200_416_and_size_overflow`
9. `sha1_pure_rust_matches_rfc3174_standard_test_vectors`
10. `b2_authorize_and_upload_parsers_and_cap_exceeded_error_classification`
11. `b2_backup_dry_run_creates_valid_wal_safe_sqlite_snapshot_with_hashes`
12. `keyring_validators_reject_invalid_secrets_and_mask_without_leaking`
13. `vault_sync_from_local_manifest_exposes_items_in_studio_catalog_without_duplicates`
14. `apply_cached_vault_sfx_inserts_audio_clip_into_composition`

### 6.2 Validation consolidée (Code-Only First → 1 seule passe de vérification)
Écrire **tout le code et tous les tests d'abord**, puis exécuter une seule passe consolidée sur les bons crates (sans `--jobs 2`) :
1. Vérifier les fichiers protégés (`Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`) : **0 modification**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (`0` erreur) puis `pnpm --dir native/track-content-desktop/resources/ui-v2 build` (code 0).
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` (code 0, `0` warning, `0` `#[allow(dead_code)]`, `0` `Command::new` brut).
4. Tests ciblés sur les bons crates (tous hors-ligne, **> 0 tests exécutés sur chaque cible**) :
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio asset_vault`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio catalog`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli vault`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli agent_registry`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli schemas`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands`
5. Smoke tests CLI hors-ligne sur le binaire compilé (profil isolé) :
   - `editing-studio vault status` (retourne le budget cache, 0 secret brut, 3 fournisseurs masqués)
   - `editing-studio vault backup --dry-run` (retourne `ok: true`, `dryRun: true`, `sha256`, `sha1`, `sizeBytes > 0`)
   - `editing-studio vault prune --dry-run`
   - `agent search "vault"` (retourne les 6 routes `cli.editing_studio.vault.*`)
   - `agent schema studio-vault-request.v1`
6. Rédiger `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE2-REPORT.md` avec les tailles exactes en octets de tous les fichiers créés/modifiés, la liste des écarts éventuels justifiés, ce qui reste à tester en ligne avec de vraies clés, et les sorties exactes des portes.
