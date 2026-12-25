# LOT-FREE3-SPEC — Index Edge Cloudflare Workers + D1 (`edge_sync.rs`), Détourage Optionnel Poof API & Fonds Cloudflare Flux-1-schnell avec Matelas STT Protégé

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-25  
**Socle vérifié :** `main @ 6e4814fe` (Lots FREE-1 & FREE-2 validés et commités ; seuls 2 fichiers `docs/native-export-unified/*` sont en attente sur disque — NE PAS LES TOUCHER).  
**Plan parent :** `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE3-REPORT.md`

---

## 0. Inventaire exact & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock` *(0 nouvelle dépendance — `reqwest`, `sha2`, `keyring`, `base64`, `image`, `serde_json`, `url`, `uuid`, `time` déjà présents)*
- `native/track-content-desktop/src/storage/`
- `native/track-content-desktop/src/editing_studio/cloud_stt/*` *(Lot FREE-1 figé — `cloud_stt::keyring::resolve_credentials` est déjà `pub`, et `cloud-stt-quotas.json` se lit en lecture seule)*
- `native/track-content-desktop/docs/native-export-unified/*` *(chantier parallèle EXP-4.1)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` o) ; chaque module sous `src/editing_studio/asset_vault/` et `src/editing_studio/frame_studio/` **< 28 000 o** (`edge_sync.rs` **< 16 000 o**, `creative_cloud.rs` **< 22 000 o**, `creative_cloud_tests.rs` **< 20 000 o**).
- `src/editing_studio/frame_studio/decompose.rs` (26 451 o) doit rester **< 32 000 o** (toute la logique Poof / Flux / quotas vit dans `creative_cloud.rs`).
- **0 fichier UI v2 > 45 Ko** (`46 080` o) ; `StudioVaultPanel.svelte` (11 223 o) **< 18 000 o** ; `FrameDesignInspectorPanel.svelte` (7 888 o) **< 18 000 o** ; `frameDesignStore.svelte.ts` **< 16 000 o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** brut, **0 appel réseau** dans `cargo test`, **0 couleur hex/rgba codée en dur** dans les nouveaux styles Svelte (`100 %` `tokens.css` Clair & Sombre).

### Nouveaux fichiers à créer (9 fichiers)
1. `native/track-content-desktop/resources/cloud-edge/catalog-worker/schema.sql` — Schéma SQLite D1 minimaliste (`vault_assets`, `vault_meta`).
2. `native/track-content-desktop/resources/cloud-edge/catalog-worker/worker.js` — Cloudflare Worker ES Module (0 dépendance npm, `GET /v1/health`, `GET /v1/manifest` avec `ETag`/`If-None-Match` 304, `POST /v1/manifest` protégé par `EDGE_ADMIN_TOKEN` en comparaison temps-constant + `D1 batch`, en-têtes `Cache-Control`).
3. `native/track-content-desktop/resources/cloud-edge/catalog-worker/wrangler.toml.example` — Gabarit sans carte bancaire (binding `DB` D1 uniquement, zéro R2).
4. `native/track-content-desktop/resources/cloud-edge/catalog-worker/README.md` — Guide court de déploiement 0 € (compte Cloudflare sans carte, création D1, `wrangler deploy`, secret `EDGE_ADMIN_TOKEN`, limites D1 5 Go / 5M lect/j avec blocage dur sans surcoût).
5. `native/track-content-desktop/src/editing_studio/asset_vault/edge_sync.rs` — Synchronisation ETag/304 (`fetch_manifest_with_etag`) et publication du manifeste local vers l'Index Edge (`push_manifest_to_edge` avec `--dry-run`, validation stricte `https://*.workers.dev`, zéro fuite du jeton).
6. `native/track-content-desktop/src/editing_studio/frame_studio/creative_cloud.rs` — Connecteurs créatifs 0 € optionnels :
   - Coffre-fort Keyring `poof-api-key:default` (repli `POOF_API_KEY`) + réutilisation directe de `cloud_stt::keyring::resolve_credentials(CloudflareWhisperTurbo)` (zéro duplication de clé Cloudflare).
   - Compteur local atomique `frame-studio-creative-quotas.json` (remise à zéro mensuelle UTC pour Poof `100/mois`, journalière UTC pour Flux) + lecture seule du solde Neurons STT dans `cloud-stt-quotas.json` afin d'imposer le **matelas STT protégé de 3 000 Neurons/j**.
   - Verrou `BILLING_REQUIRED_BLOCKED` (`assert_free_cf_image_model`) autorisant uniquement `@cf/black-forest-labs/flux-1-schnell`.
   - Connecteur **Poof API** (`POST https://api.poof.bg/v1/remove`, multipart pur Rust `Vec<u8>`, PNG RGBA vérifié).
   - Connecteur **Cloudflare Flux-1-schnell** (`POST https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/@cf/black-forest-labs/flux-1-schnell`, décodage base64/binaire → PNG, insertion calque fond/texture dans le document si `docId` fourni, support `--dry-run`).
7. `native/track-content-desktop/src/editing_studio/frame_studio/creative_cloud_tests.rs` — **≥ 12 tests unitaires 100 % hors-ligne** (0 appel réseau, 0 écriture Keyring réel).
8. `native/track-content-desktop/schemas/frame-studio-generate-bg.v1.schema.json` — Schéma Draft 2020-12 strict (`"additionalProperties": false`).
9. `native/track-content-desktop/schemas/frame-studio-cloud-config.v1.schema.json` — Schéma Draft 2020-12 strict (`"additionalProperties": false`).

### Fichiers existants à modifier (18 fichiers vérifiés sur `HEAD 6e4814fe`)
1. `native/track-content-desktop/src/editing_studio/asset_vault/downloader.rs` — Ajouter `workers.dev` (sous-domaines `*.workers.dev` uniquement, jamais `r2.dev` ni `r2.cloudflarestorage.com`) à `assert_allowed_free_vault_host` et associer `VaultAuth::EdgeIndex` dans `manifest_target`.
2. `native/track-content-desktop/src/editing_studio/asset_vault/keyring.rs` — Ajouter le slot `EDGE_TOKEN` (`edge-token:default`, env `TC_EDGE_INDEX_TOKEN`), `edge_token` dans `VaultCredentials` (sans `Debug`/`Serialize`, inclus dans `redact()`) et la sonde `edge` dans `build_provider_probes`.
3. `native/track-content-desktop/src/editing_studio/asset_vault/manifest.rs` — Ajouter `VaultAuth::EdgeIndex`.
4. `native/track-content-desktop/src/editing_studio/asset_vault/mod.rs` — Déclarer `pub mod edge_sync;`, ajouter `VaultProvider::EdgeIndex` (`"edge"`), `edge_index_url` + `edge_manifest_etag` dans `VaultSettings`, supporter `ETag` / `304 Not Modified` dans `vault_sync_manifest`, et exposer `pub fn vault_push_manifest(...)`.
5. `native/track-content-desktop/src/editing_studio/asset_vault/tests.rs` — Ajouter ≥ 3 tests hors-ligne pour `*.workers.dev` (et blocage `r2.dev`), `ETag`/`304`, et `vault_push_manifest` (validation + payload + `dry_run`).
6. `native/track-content-desktop/src/agent_cli/editing_studio/vault.rs` — Ajouter `push-manifest [--edge-url <url>] [--manifest-path <path>] [--dry-run]` et `--edge-url` dans `config`.
7. `native/track-content-desktop/src/ui_bridge/studio_vault.rs` — Ajouter `"studio.vault.push_manifest"` et supporter `edgeUrl`/`edge_url` dans `studio.vault.config`.
8. `native/track-content-desktop/schemas/studio-vault-request.v1.schema.json` — Étendre `provider.enum` à `["hf", "github", "b2", "edge"]` et ajouter `"edgeUrl": { "type": "string", "pattern": "^https://" }`.
9. `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` — Ajouter `cli.editing_studio.vault.push_manifest` ↔ `studio.vault.push_manifest` et mettre à jour la doc de `vault config`.
10. `native/track-content-desktop/src/editing_studio/frame_studio/mod.rs` — Déclarer `pub mod creative_cloud;` et `#[cfg(test)] mod creative_cloud_tests;`.
11. `native/track-content-desktop/src/editing_studio/frame_studio/cloud.rs` — Aligner `read_gemini_api_key()` pour lire d'abord `voice_studio::active_account_id()` avant `"default"` et `GEMINI_API_KEY` (cohérence avec FREE-1).
12. `native/track-content-desktop/src/editing_studio/frame_studio/decompose.rs` — Enrichir `FrameStudioRuntimeProbe` (champs `poof_cutout_ready`, `cf_flux_ready`, `cf_neurons_remaining_for_images`, `cf_stt_reserved_neurons`, `commercial_notice_fr`) et brancher `strategy == "poof_cutout_free"` (détourage RGBA via `creative_cloud::remove_background_with_poof` → création `subject_cutout.png` + `clean_plate.png` par diffusion pur Rust autour du masque alpha réel du sujet, avec repli propre vers `google_flow_cef` + `native_rust` si erreur/indisponible).
13. `native/track-content-desktop/schemas/frame-studio-decompose.v1.schema.json` — Ajouter `"poof_cutout_free"` à l'`enum` de `strategy`.
14. `native/track-content-desktop/src/agent_cli/editing_studio/frame_studio.rs` & `src/ui_bridge/studio_frame_studio.rs` & `src/agent_registry/catalog_cli_frame_studio.rs` & `src/agent_cli/schemas.rs` — Ajouter les 2 paires 1:1 `generate-bg` ↔ `studio.frame_studio.generate_bg` et `cloud-config` ↔ `studio.frame_studio.cloud_config`, embarquer les 2 nouveaux schémas, et ajouter `"studio.frame_studio.cloud_config"` uniquement si lecture seule ? Non : `cloud_config` peut écrire une clé → reste en écriture (`R::Write`) ; aucune nouvelle méthode lecture seule à ajouter dans `guard.rs` (`probe` y est déjà).
15. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` — Enregistrer les nouveaux fichiers Rust et schémas dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.
16. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioVault.svelte.ts` & `StudioVaultPanel.svelte` — Ajouter le support `provider: 'edge'`, le champ `URL Index Edge (*.workers.dev)` et le bouton discret `Pousser` (`pushManifest()`).
17. `native/track-content-desktop/resources/ui-v2/src/lib/frameDesignStore.svelte.ts` & `FrameDesignInspectorPanel.svelte` — Exposer `generateBackground(...)`, `saveCloudConfig(...)`, le bouton opt-in **Détourage Poof (0 €)** et le tiroir pliable **Fonds Cloudflare Flux & Clé Poof (0 €)** (100 % `tokens.css`).
18. `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md` *(mis à jour en fin de lot)*.

---

## Étape 1 — Index Edge Cloudflare Workers Free + D1 (`resources/cloud-edge/catalog-worker/` & `asset_vault/edge_sync.rs`)

### 1.1 Template Cloudflare Worker + D1 (`resources/cloud-edge/catalog-worker/`)
- **`schema.sql` :**
  ```sql
  CREATE TABLE IF NOT EXISTS vault_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
  );
  CREATE TABLE IF NOT EXISTS vault_assets (
    slug TEXT PRIMARY KEY,
    domain TEXT NOT NULL,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    subtitle TEXT NOT NULL,
    entry_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
  );
  CREATE INDEX IF NOT EXISTS idx_vault_assets_domain ON vault_assets(domain, category);
  ```
- **`worker.js` :**
  - `GET /v1/health` → `200 OK` JSON `{ ok: true, service: "tc-catalog-edge", schemaVersion: 1 }`.
  - `GET /v1/manifest` → lit `vault_meta.etag` et `vault_meta.updated_at` ; si `If-None-Match` correspond à l'`ETag` courant, renvoie **`304 Not Modified`** (0 lecture de lignes `vault_assets`, économise le quota D1 !) ; sinon lit `vault_assets` triés par `slug`, retourne `{ schemaVersion: 1, updatedAt, assets }` avec `ETag: "<etag>"` et `Cache-Control: private, max-age=60`. Si `EDGE_READ_TOKEN` est défini dans `env`, exige `Authorization: Bearer <token>`.
  - `POST /v1/manifest` → exige `env.EDGE_ADMIN_TOKEN` et `Authorization: Bearer <token>` comparé en temps constant (`crypto.subtle.timingSafeEqual` ou XOR constant-length), vérifie `schemaVersion === 1` et `Array.isArray(body.assets)`, calcule l'`ETag` SHA-256 via `crypto.subtle.digest("SHA-256", ...)`, puis exécute un `env.DB.batch([...])` atomique (`DELETE FROM vault_assets`, inserts préparés, upsert `vault_meta` `etag` + `updated_at`), et retourne `{ ok: true, assetCount, etag, updatedAt }`.
- **`wrangler.toml.example` :** uniquement `name`, `main = "worker.js"`, `compatibility_date`, et `[[d1_databases]]` (AUCUN binding R2, zéro carte).

### 1.2 Client Rust `asset_vault/edge_sync.rs`
- **Validation stricte de l'URL Edge (`assert_allowed_edge_index_url`) :**
  - Exige `https://` strict, sans port ni identifiants, sur un sous-domaine de `workers.dev` (`<nom>.<sous-domaine>.workers.dev`, jamais `workers.dev` nu, jamais `r2.dev` ni `r2.cloudflarestorage.com` qui doivent renvoyer `BILLING_REQUIRED_BLOCKED`).
  - Normalise l'URL de base (retire un éventuel suffixe `/v1/manifest` ou `/` final) et dérive `{base}/v1/manifest`.
- **Synchronisation `ETag` / `304 Not Modified` :**
  - Quand `vault_sync_manifest` interroge une URL distante, envoie `If-None-Match: {saved_etag}` si un `edge_manifest_etag` est enregistré pour cette même URL et que le fichier local `catalog-index.v1.json` existe encore.
  - Si le serveur répond `304 Not Modified` : ne retélécharge pas le corps, conserve le manifeste local et retourne `{ ok: true, notModified: true, assetCount, cachedCount, etag }`.
  - Si `200 OK` : parse & valide via `manifest::parse_manifest`, sauvegarde atomiquement le manifeste local et enregistre le nouvel `ETag` dans `vault-settings.json`.
- **Publication `vault_push_manifest(edge_url, manifest_path, dry_run)` :**
  - Charge et valide le manifeste (`manifest_path` si fourni, sinon `paths.manifest()` local).
  - Résout l'URL Edge (`edge_url` ou `settings.edge_index_url`) et valide via `assert_allowed_edge_index_url`.
  - En `dry_run: true` : **0 appel réseau**, retourne `{ ok: true, dryRun: true, endpoint, assetCount, payloadBytes, sha256, edgeTokenConfigured }`.
  - En `dry_run: false` : exige `edge_token` (Keyring `edge-token:default` ou `TC_EDGE_INDEX_TOKEN`), envoie `POST {base}/v1/manifest` avec `Authorization: Bearer <edge_token>`, lit `etag` et met à jour `edge_manifest_etag` localement.

---

## Étape 2 — Connecteurs Créatifs Optionnels 0 € (`frame_studio/creative_cloud.rs`)

### 2.1 Verrou 0 € `BILLING_REQUIRED_BLOCKED` & Budget Partagé Neurons Cloudflare
1. **Liste blanche stricte des modèles image Cloudflare gratuits (`pub fn assert_free_cf_image_model(model: &str) -> Result<(), String>`) :**
   - Constante : `pub const FREE_CF_FLUX_MODEL: &str = "@cf/black-forest-labs/flux-1-schnell";`
   - Seul `@cf/black-forest-labs/flux-1-schnell` est autorisé. Tout autre modèle (ex. `@cf/black-forest-labs/flux-1-dev`, `gemini-nano-banana-3`, etc.) retourne immédiatement :
     `Err("BILLING_REQUIRED_BLOCKED: Modèle image '{model}' non autorisé en mode 0 € gratuit. Seul @cf/black-forest-labs/flux-1-schnell est autorisé.")`.
2. **Formule exacte du coût Neurons (`pub fn estimate_flux_neurons(width: u32, height: u32, steps: u32) -> f64`) :**
   - `tiles = width.div_ceil(512) * height.div_ceil(512)`
   - `cost = (tiles as f64) * 4.80 + (steps as f64) * 9.60`
   - Exemples vérifiés : `1024×1024`, `4` étapes → `4 × 4.80 + 4 × 9.60 = 57.60 Neurons` ; `512×512`, `4` étapes → `43.20 Neurons`.
3. **Matelas prioritaire STT protégé (`CF_DAILY_NEURONS_BUDGET = 10_000.0`, `CF_STT_RESERVED_NEURONS = 3_000.0`, `CF_IMAGE_MAX_COMBINED = 7_000.0`) :**
   - `read_stt_neurons_used_today(stt_quota_path, now_epoch_sec) -> f64` lit en **lecture seule** `<desktop_data>/editing-studio/cloud-stt-quotas.json` : si `utcDay == today_utc`, calcule `cloudflare.audioSeconds / 60.0 * 46.63` (sinon `0.0`).
   - `CreativeQuotaStore` (fichier atomique `<desktop_data>/editing-studio/frame-studio-creative-quotas.json`) suit :
     - `utcDay` + `cfFluxNeuronsUsed` + `cfFluxImagesCount` (remis à 0 chaque jour UTC),
     - `utcMonth` (`YYYY-MM`) + `poofCutoutsUsed` (remis à 0 chaque mois UTC, plafond dur `100`, bascule préventive à `95`).
   - `remaining_neurons_for_images(stt_used_today, now)` = `(7_000.0 - stt_used_today - cf_flux_neurons_used).max(0.0)` (ainsi, même si `flux` épuise tout son plafond, **3 000 Neurons restent toujours intacts pour le repli STT audio**).
   - Si `next_cost > remaining_neurons_for_images` : refuse proprement avant tout appel réseau (`"Quota journalier Cloudflare Images atteint : 3 000 Neurons restent réservés en priorité au STT audio."`).

### 2.2 Connecteur Optionnel Poof API (`poof_cutout_free`)
- Clé stockée dans Windows Keyring (`TrackContentDesktop`, entrée `poof-api-key:default`, repli `POOF_API_KEY`, validation ASCII 16..=200 chars).
- Endpoint : `POST https://api.poof.bg/v1/remove` (`x-api-key: <poof_key>`, `https_only(true)`, timeout 60 s).
- Constructeur `multipart/form-data` **en pur Rust** (`pub fn build_poof_multipart_body(boundary: &str, filename: &str, image_bytes: &[u8]) -> Vec<u8>`) envoyant `image_file`, `format = "png"`, `channels = "rgba"`. Plafond d'entrée : `10 Mio`.
- Vérification de la réponse : `200 OK` + en-tête magique PNG (`\x89PNG\r\n\x1a\n`), sauvegarde atomique dans `<doc_dir>/subject_cutout.png`, décompte `+1` dans `CreativeQuotaStore`, puis reconstruction du `clean_plate.png` en pur Rust à partir du masque alpha réel du sujet détouré (diffusion sur les pixels où `alpha > 24`).
- Si la clé est absente, le quota mensuel épuisé (`>= 95/100`), ou si Poof échoue : repli propre dans `decompose.rs` vers `google_flow_cef` + `native_rust` avec `fallback_reason` explicite et **0 crédit décompté**.

### 2.3 Connecteur Génération de Fonds / Textures Cloudflare Flux (`generate_background_with_cf_flux`)
- Struct de requête `GenerateBgRequest` (`doc_id: Option<String>`, `prompt: String` 3..=600 chars, `width: u32` défaut `1024` dans `{512, 768, 1024}`, `height: u32` défaut `1024` dans `{512, 768, 1024}`, `steps: u32` défaut `4` dans `1..=8`, `model: Option<String>` défaut `FREE_CF_FLUX_MODEL`, `layer_name: Option<String>`, `dry_run: bool`).
- Contrôles préalables dans l'ordre :
  1. `assert_free_cf_image_model(&model)?` (`BILLING_REQUIRED_BLOCKED` immédiat si non gratuit).
  2. Validation `prompt`, `width`, `height`, `steps` et calcul `estimated_neurons = estimate_flux_neurons(width, height, steps)`.
  3. Contrôle du matelas STT via `CreativeQuotaStore` + `read_stt_neurons_used_today`.
  4. En `dry_run: true` : **0 appel réseau**, retourne `{ ok: true, dryRun: true, model, width, height, steps, estimatedNeurons, remainingForImagesAfter, sttReservedNeurons: 3000.0, cloudflareConfigured }`.
  5. En `dry_run: false` : lit les identifiants Cloudflare via `cloud_stt::keyring::resolve_credentials(CloudSttProviderKind::CloudflareWhisperTurbo)`, appelle `POST https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/@cf/black-forest-labs/flux-1-schnell`, parse `parse_cf_flux_image_bytes` (supporte JSON `{ "result": { "image": "<base64>" } }` ET réponse binaire JPEG/PNG directe), décode et ré-encode proprement en PNG via `image::load_from_memory`, enregistre le PNG sur disque, décompte `estimated_neurons` dans `CreativeQuotaStore`, et si `doc_id` est fourni, ajoute un calque `BackgroundCleanPlate` (ou `ImageLayer` si un fond existe déjà) dans le `FrameCanvasDocument` + recalcule l'overscan + sauvegarde SQLite.

---

## Étape 3 — Parité 100 % Agent-First (CLI / RPC / Schémas / SSOT) & UI v2

### 3.1 Nouvelles paires 1:1 CLI ↔ RPC ↔ SSOT (3 paires, 0 exception non mappée)
1. **Vault Edge Push :**
   - CLI : `editing-studio vault push-manifest [--edge-url <url>] [--manifest-path <path>] [--dry-run]`
   - RPC : `studio.vault.push_manifest`
   - SSOT : `cli.editing_studio.vault.push_manifest` (schéma `studio-vault-request.v1.schema.json`)
2. **Frame Studio Génération Fond/Texture Flux 0 € :**
   - CLI : `editing-studio frame-studio generate-bg <request.json> [--dry-run]`
   - RPC : `studio.frame_studio.generate_bg` (émet `studio.frame_studio.updated` si `docId` fourni et `!dry_run` ; mappe `BILLING_REQUIRED_BLOCKED` → `"billing_required_blocked"`)
   - SSOT : `cli.editing_studio.frame_studio.generate_bg` (schéma `frame-studio-generate-bg.v1.schema.json`)
3. **Frame Studio Config Clés Créatives (Poof Keyring + statut Cloudflare partagé) :**
   - CLI : `editing-studio frame-studio cloud-config [--provider <poof>] [--api-key <key>] [--delete]` (sans flag : renvoie le statut masqué Poof + Cloudflare + Gemini + quotas Neurons/Poof du jour/mois)
   - RPC : `studio.frame_studio.cloud_config`
   - SSOT : `cli.editing_studio.frame_studio.cloud_config` (schéma `frame-studio-cloud-config.v1.schema.json`)

### 3.2 Interface UI v2 (100 % `tokens.css` Clair & Sombre)
1. **`StudioVaultPanel.svelte` (< 18 Ko) :**
   - Dans `<details> Clés & Paramètres`, ajouter la ligne fournisseur **Index Edge (Cloudflare D1)** (`provider: 'edge'`, champ `Jeton Edge`, champ `URL Index Edge (*.workers.dev)`), et dans les actions 1-clic un bouton discret `Pousser` (`studioVault.pushManifest()`) actif uniquement quand une URL Edge est enregistrée.
2. **`FrameDesignInspectorPanel.svelte` (< 18 Ko) + `frameDesignStore.svelte.ts` (< 16 Ko) :**
   - Dans **Moteur 0 € · Zéro IA Locale** : ajouter le bouton optionnel **Détourage Poof (0 € opt-in)** (`frameDesign.decompose('poof_cutout_free')`) avec infobulle claire (*« 100/mois gratuits — vérifier les droits commerciaux »*).
   - Ajouter un tiroir pliable `<details>` **Fonds Cloudflare Flux & Clés 0 €** :
     - Champ prompt texture/fond + bouton **Générer fond Flux (0 €)** (`studio.frame_studio.generate_bg`) + indicateur discret du solde Neurons image (`X / 7 000 Neurons · 3 000 réservés STT`).
     - Champ `type="password"` (`autocomplete="off"`) `Clé Poof API` + `Enregistrer` / `Effacer` + mention que Cloudflare réutilise automatiquement les identifiants enregistrés dans **Légendes → Clés Cloud 0 €**.

---

## Étape 4 — Tests Unitaires Obligatoires (≥ 15 Nouveaux Tests 100 % Hors-Ligne) & Passe Unique de Validation

### 4.1 Tests unitaires (0 appel réseau, 0 écriture Keyring réel)
- **Dans `src/editing_studio/asset_vault/tests.rs` (≥ 3 nouveaux tests) :**
  1. `edge_index_host_allows_workers_dev_and_blocks_r2_with_billing_code`
  2. `edge_sync_honors_etag_304_without_overwriting_local_manifest`
  3. `edge_push_manifest_dry_run_validates_endpoint_and_hashes_payload`
- **Dans `src/editing_studio/frame_studio/creative_cloud_tests.rs` (≥ 12 tests) :**
  1. `cf_image_model_whitelist_allows_flux_schnell_and_blocks_paid_models`
  2. `flux_neurons_estimator_matches_cloudflare_tile_and_step_pricing`
  3. `stt_neurons_reserve_3000_is_always_protected_against_flux_generation`
  4. `creative_quota_store_resets_daily_for_flux_and_monthly_for_poof`
  5. `poof_multipart_builder_produces_valid_rfc7578_payload`
  6. `poof_png_magic_validator_rejects_html_or_json_errors`
  7. `poof_key_validator_rejects_bad_secrets_and_never_leaks_in_probe`
  8. `cf_flux_response_parser_decodes_json_base64_and_raw_image_bytes`
  9. `generate_bg_dry_run_checks_model_and_returns_exact_neurons_quote`
  10. `generate_bg_rejects_invalid_dimensions_steps_or_empty_prompt`
  11. `decompose_poof_without_key_falls_back_cleanly_to_flow_and_native_rust`
  12. `clean_plate_from_alpha_mask_fills_subject_without_transparent_holes`

### 4.2 Validation consolidée (Code-Only First → 1 seule passe de vérification)
Écrire **tout le code et tous les tests d'abord**, puis exécuter une seule passe consolidée sur les bons crates :
1. Vérifier les fichiers protégés (`Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `docs/native-export-unified/*`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`) : **0 modification**.
2. Vérifier la syntaxe JS du Worker : `node --check native/track-content-desktop/resources/cloud-edge/catalog-worker/worker.js` (code 0).
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (`0` erreur) puis `pnpm --dir native/track-content-desktop/resources/ui-v2 build` (code 0).
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` (code 0, `0` warning, `0` `#[allow(dead_code)]`, `0` `Command::new` brut).
5. Tests ciblés hors-ligne sur les bons crates (**> 0 tests sur chaque cible**) :
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio asset_vault`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio frame_studio`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio cloud_stt`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli vault`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli agent_registry`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli schemas`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands`
6. Smoke tests CLI hors-ligne sur le binaire compilé (profil isolé) :
   - `editing-studio frame-studio probe` (retourne `poofCutoutReady`, `cfFluxReady`, `cfNeuronsRemainingForImages`, `cfSttReservedNeurons`)
   - `editing-studio frame-studio cloud-config` (retourne les statuts masqués sans secret brut)
   - `editing-studio frame-studio generate-bg '{"prompt":"dark paper texture","width":1024,"height":1024,"steps":4}' --dry-run` (retourne `estimatedNeurons: 57.6`, `sttReservedNeurons: 3000.0`)
   - `editing-studio vault push-manifest --edge-url https://demo.example.workers.dev --manifest-path <temp> --dry-run` (ou contrôle refus propre si manifeste absent)
   - `agent search "generate-bg"` et `agent search "push-manifest"`
7. Rédiger `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE3-REPORT.md` (tailles exactes en octets de tous les fichiers créés/modifiés, écarts éventuels justifiés, ce qui reste à tester en ligne avec de vraies clés, sorties des portes) et mettre à jour le statut de FREE-3 dans `MASTER-PLAN.md`.
