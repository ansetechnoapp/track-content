# LOT-FREE5-EPHEMERAL-MEDIA-SPEC — Moteurs IA Image Éphémères 0 € (Cloudinary + ImageKit) dans `Frame & Design` & Hub Connexions (14 services)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-25  
**Socle vérifié :** `main @ ef44dc4a` (arbre propre, Lots FREE-1 à FREE-4 validés et commités).  
**Plan parent :** `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE5-REPORT.md`

---

## 0. Inventaire exact & Garde-fous stricts

### Objectif produit
Intégrer **Cloudinary (Free · 25 crédits / 30 j glissants · usage commercial autorisé)** et **ImageKit (Forever Free · 650 Extension Units / mois à plafond dur)** exclusivement en **mode IA Image Éphémère (0 Mo stocké en permanence)** dans l'atelier **Frame & Design** et dans **Paramètres → Connexions & Clés API** :
1. **Détourage sujet 1-clic commercialement solide (cascade automatique `auto_cloud_cutout`) :**
   **Cloudinary (`e_background_removal`, 75 tx ≈ ~250–300/mois)** → **ImageKit (`e-bgremove`, 10 u ≈ 65/mois)** → **Poof (opt-in, 95/mois)** → **Google Flow CEF** → **`native_rust`**.
2. **Nouvelle capacité « Upscale / Restauration d'archives & Remplacement de fond IA (0 €) » (`frame-studio enhance`) :**
   - **ImageKit `e-upscale`** (5 u → **130 upscales IA/mois** pour les photos d'archives basse résolution < 16 MP),
   - **ImageKit `e-retouch`** (5 u → **130 retouches/mois**),
   - **Cloudinary `e_enhance`** (100 tx → **~200 restaurations/mois**),
   - **Cloudinary `e_gen_background_replace`** (230 tx → **~80–100 remplacements de fond IA/mois** avec prompt optionnel),
   - Mode **`auto_upscale`** (ImageKit `e-upscale` → Cloudinary `e_enhance`).
3. **Invariant Mode Éphémère Garanti :** chaque appel Cloudinary ou ImageKit téléverse la frame sous un identifiant temporaire `tc_tmp_<uuid>`, récupère le PNG transformé (avec gestion du statut asynchrone Cloudinary HTTP `423` / `420`), puis **supprime systématiquement le fichier distant** (`image/destroy` ou `DELETE /v1/files/{fileId}`) **même en cas d'erreur de téléchargement**, afin que le stockage cloud reste à ~0 Mo.
4. **Exclusion stricte de Publitio** (aucune IA gratuite, 1080p bloqué, 0 valeur ajoutée) et **blocage dur de `e-removedotbg` sur ImageKit** (130 u/image = gaspillage immédiat du quota gratuit → `BILLING_REQUIRED_BLOCKED`).
5. **Centralisation dans Paramètres → Connexions & Clés API :** ajout des 2 cartes **Cloudinary** et **ImageKit** avec guides `?` étape par étape et URLs officielles whitelistées (le Hub passe proprement de 12 à **14 services**).

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock` *(0 nouvelle dépendance)*
- `native/track-content-desktop/src/storage/`
- `native/track-content-desktop/src/editing_studio/cloud_stt/*`
- `native/track-content-desktop/docs/native-export-unified/*`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` o) ; `ephemeral_media.rs` **< 24 000 o** ; `ephemeral_media_tests.rs` **< 20 000 o** ; `creative_quota.rs` **< 14 000 o** ; `creative_cloud.rs` **< 24 000 o** ; `decompose.rs` **< 34 000 o**.
- **0 fichier UI v2 > 45 Ko** (`46 080` o) ; `FrameDesignInspectorPanel.svelte` **< 18 000 o** ; `frameDesignStore.svelte.ts` **< 16 000 o** ; `ConnectionServiceCard.svelte` **< 19 000 o** *(si besoin, extraire `ConnectionKeyFields.svelte` pour rester très propre sous 16 Ko)*.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** brut, **0 appel réseau** dans `cargo test`, **0 couleur hex/rgba codée en dur** dans les styles Svelte (`100 %` `tokens.css` Clair & Sombre).

### Nouveaux fichiers à créer (3 fichiers)
1. `native/track-content-desktop/src/editing_studio/frame_studio/ephemeral_media.rs` — Clés Windows Keyring Cloudinary & ImageKit (`TrackContentDesktop`, structs sans `Debug` ni `Serialize`), constructeurs multipart pur Rust (`Vec<u8>`), constructeurs d'URL de transformation stricts, polling borné HTTP `423`/`420`, **garde RAII de suppression cloud garantie** (`EphemeralRemoteGuard`), cascade détourage (`cutout_with_ephemeral_cascade`) et moteur `enhance_frame_document(...)` (`--dry-run` inclus).
2. `native/track-content-desktop/src/editing_studio/frame_studio/ephemeral_media_tests.rs` — **≥ 14 tests unitaires 100 % hors-ligne** (0 appel réseau, 0 écriture Keyring réel).
3. `native/track-content-desktop/schemas/frame-studio-enhance.v1.schema.json` — Schéma Draft 2020-12 strict (`"additionalProperties": false`) pour `editing-studio frame-studio enhance` / `studio.frame_studio.enhance`.

### Fichiers existants à modifier (vérifiés sur `HEAD ef44dc4a`)
1. `native/track-content-desktop/src/editing_studio/frame_studio/mod.rs` — Déclarer `pub mod ephemeral_media;` et `#[cfg(test)] mod ephemeral_media_tests;`.
2. `native/track-content-desktop/src/editing_studio/frame_studio/creative_quota.rs` — Étendre `CreativeUsage` (rétrocompatible via `#[serde(default)]`) avec :
   - `cloudinary_events: Vec<CloudinaryTxEvent>` (fenêtre glissante 30 jours, `CLOUDINARY_MONTHLY_TX_BUDGET = 25_000`, arrêt préventif `CLOUDINARY_SAFE_TX_LIMIT = 22_000`, coûts exacts : `e_background_removal = 75`, `e_enhance = 100`, `e_gen_background_replace = 230`),
   - `imagekit_units_used: u32` (remise à zéro mensuelle UTC `utc_month`, `IMAGEKIT_MONTHLY_UNITS_LIMIT = 650`, arrêt préventif `IMAGEKIT_SAFE_UNITS_LIMIT = 620`, coûts exacts : `e-upscale = 5`, `e-retouch = 5`, `e-bgremove = 10`),
   - fonctions pures `assert_allowed_cloudinary_transform(&str)` et `assert_allowed_imagekit_transform(&str)` renvoyant `BILLING_REQUIRED_BLOCKED` sur `e-removedotbg` ou toute transformation hors liste blanche.
3. `native/track-content-desktop/src/editing_studio/frame_studio/creative_cloud.rs` — Étendre `CreativeCloudConfigRequest` & `cloud_config(...)` pour gérer `provider: "poof" | "cloudinary" | "imagekit"` (champs optionnels `cloud_name`, `api_key`, `api_secret`, `private_key`, `url_endpoint`, `delete`) et retourner les sondes masquées + quotas Cloudinary/ImageKit dans `cloud_config` et `creative_readiness()`.
4. `native/track-content-desktop/src/editing_studio/frame_studio/decompose.rs` — Enrichir `FrameStudioRuntimeProbe` (`cloudinary_ready`, `imagekit_ready`, `cloudinary_tx_remaining`, `imagekit_units_remaining`) et ajouter les stratégies `"auto_cloud_cutout"`, `"cloudinary_cutout_free"` et `"imagekit_cutout_free"` (avec repli propre vers Flow CEF + `native_rust`, `fallback_reason` explicite et `0` crédit compté en cas d'échec).
5. `native/track-content-desktop/schemas/frame-studio-decompose.v1.schema.json` & `schemas/frame-studio-cloud-config.v1.schema.json` — Ajouter les nouvelles stratégies et les champs Cloudinary/ImageKit en maintenant `"additionalProperties": false`.
6. `native/track-content-desktop/src/agent_cli/editing_studio/frame_studio.rs`, `src/agent_cli/schemas.rs`, `src/ui_bridge/studio_frame_studio.rs` & `src/agent_registry/catalog_cli_frame_studio.rs` — Ajouter la **13e paire 1:1** `editing-studio frame-studio enhance <request.json> [--dry-run]` ↔ `studio.frame_studio.enhance` ↔ `cli.editing_studio.frame_studio.enhance` (émet `studio.frame_studio.updated` si `!dry_run`, mappe `BILLING_REQUIRED_BLOCKED` → `"billing_required_blocked"`), étendre les flags CLI de `frame-studio cloud-config` (`--cloud-name`, `--api-secret`, `--private-key`, `--url-endpoint`) et enregistrer `frame-studio-enhance.v1.schema.json`.
7. `native/track-content-desktop/src/connections_hub/guides.rs`, `src/connections_hub/mod.rs`, `src/connections_hub/tests.rs` & `schemas/connections-hub-request.v1.schema.json` — Ajouter **Cloudinary** (`"cloudinary"`) et **ImageKit** (`"imagekit"`) dans le groupe `ai_media` (*IA Voix, Sous-titres & Visuels*) → **14 services** au total, mettre à jour les tests (`ALL_SERVICE_GUIDES.len() == 14`).
8. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` — Enregistrer les nouveaux fichiers Rust et schéma dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.
9. `native/track-content-desktop/resources/ui-v2/src/lib/connectionsHub.svelte.ts` & `ConnectionServiceCard.svelte` *(+ `ConnectionKeyFields.svelte` si extraction utile)* — Supporter la saisie/suppression Keyring de `cloudinary` (`cloudName`, `apiKey`, `apiSecret`) et `imagekit` (`privateKey`, `urlEndpoint`), et aligner `totalCount` fallback sur `14`.
10. `native/track-content-desktop/resources/ui-v2/src/lib/frameDesignStore.svelte.ts` & `FrameDesignInspectorPanel.svelte` — Ajouter les boutons **Détourage Cloud 0 € (Auto)** (`decompose('auto_cloud_cutout')`) et **Upscale / Restaurer Archive (0 €)** (`enhance('auto_upscale')`), afficher les soldes Cloudinary/ImageKit dans le tiroir `Fonds & Outils Cloud 0 €`, et diriger la configuration des clés vers `Paramètres → Connexions & Clés API`.
11. `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md` *(mis à jour après validation)*.

---

## Étape 1 — Contrats API Vérifiés (Décembre 2026) & Mode Éphémère Garanti (`ephemeral_media.rs`)

### 1.1 Stockage Windows Keyring (`TrackContentDesktop` — 0 secret brut exposé)
- **Cloudinary (`CloudinaryCredentials`, sans `Debug` ni `Serialize`) :**
  - `cloudinary-cloud-name:default` (env `CLOUDINARY_CLOUD_NAME`) — validation : `1..=64` chars `[a-z0-9_-]` (minuscules strictes pour l'URL).
  - `cloudinary-api-key:default` (env `CLOUDINARY_API_KEY`) — validation : ASCII imprimable `6..=64` chars sans espace.
  - `cloudinary-api-secret:default` (env `CLOUDINARY_API_SECRET`) — validation : ASCII imprimable `12..=128` chars sans espace.
- **ImageKit (`ImageKitCredentials`, sans `Debug` ni `Serialize`) :**
  - `imagekit-private-key:default` (env `IMAGEKIT_PRIVATE_KEY`) — validation : ASCII imprimable `16..=200` chars sans espace.
  - `imagekit-url-endpoint:default` (env `IMAGEKIT_URL_ENDPOINT`) — validation stricte URL HTTPS sur `ik.imagekit.io` (`https://ik.imagekit.io/<id>` sans port, sans identifiants, sans traversée `..`, sans `/` final après normalisation). Tout autre hôte non-ImageKit est refusé.

### 1.2 Protocole Cloudinary Éphémère (vérifié doc Cloudinary déc. 2026)
1. **Authentification :** HTTP Basic Auth (`Authorization: Basic base64("{api_key}:{api_secret}")`) en en-tête uniquement (JAMAIS dans l'URL) — officiellement recommandé pour Upload API et Destroy.
2. **Upload temporaire :**
   - `POST https://api.cloudinary.com/v1_1/{cloud_name}/image/upload`
   - `multipart/form-data` en pur Rust (`Vec<u8>`) : champs `public_id = "tc_tmp_{uuid}"`, `overwrite = "true"`, `file` (PNG/JPEG, plafond local `10 Mio`).
   - Parse pure `parse_cloudinary_upload_response(&Value) -> Result<String, String>` : extrait `public_id` (et vérifie que le préfixe est bien `tc_tmp_`).
3. **Garde de nettoyage garanti (`EphemeralRemoteGuard`) :**
   - Dès que `public_id` est obtenu, instancier un guard dont le `Drop` (ou bloc de sortie garanti) appelle `POST https://api.cloudinary.com/v1_1/{cloud_name}/image/destroy` avec Basic Auth et formulaire `public_id={public_id}&invalidate=true` (timeout court 15 s, best-effort sans paniquer).
4. **URL de transformation & Polling asynchrone HTTP `423` / `420` :**
   - Constructeur pur `build_cloudinary_transform_url(cloud_name, public_id, transform) -> Result<String, String>` :
     - `e_background_removal` → `https://res.cloudinary.com/{cloud_name}/image/upload/e_background_removal/f_png/{public_id}.png`
     - `e_enhance` → `https://res.cloudinary.com/{cloud_name}/image/upload/e_enhance/f_png/{public_id}.png`
     - `e_gen_background_replace` (avec prompt assaini RFC 3986, 3..=240 chars, sans `/`, `,`, `:`) → `https://res.cloudinary.com/{cloud_name}/image/upload/e_gen_background_replace:prompt_{encoded}/f_png/{public_id}.png`
   - Téléchargement `GET` avec boucle de sondage bornée (max **6 tentatives**, attente `2s, 3s, 4s, 5s, 5s`, total ≤ 25 s) lorsque Cloudinary répond **`423 Locked`** ou **`420`** (transformation IA en cours de génération).
   - Vérification magique PNG (`\x89PNG\r\n\x1a\n`), décompte exact dans `CreativeQuotaStore` uniquement sur `200 OK` + PNG valide, puis destruction immédiate via `image/destroy`.

### 1.3 Protocole ImageKit Éphémère (vérifié doc ImageKit déc. 2026)
1. **Authentification :** HTTP Basic Auth (`Authorization: Basic base64("{private_key}:")` — mot de passe vide, en en-tête uniquement).
2. **Upload temporaire :**
   - `POST https://upload.imagekit.io/api/v1/files/upload`
   - `multipart/form-data` en pur Rust (`Vec<u8>`) : champs `fileName = "tc_tmp_{uuid}.png"`, `folder = "/tc_tmp"`, `useUniqueFileName = "true"`, `file` (plafond local `20 Mio`, contrôle local `< 16 MP` pour `e-upscale`).
   - Parse pure `parse_imagekit_upload_response(&Value) -> Result<(String, String), String>` : extrait `(file_id, url)` et vérifie que `url` commence bien par `{url_endpoint}/`.
3. **Garde de nettoyage garanti :**
   - Dès que `file_id` est obtenu, garantir l'appel `DELETE https://api.imagekit.io/v1/files/{file_id}` avec Basic Auth (`private_key:`) à la sortie du traitement (succès ou échec).
4. **URL de transformation stricte :**
   - Constructeur pur `build_imagekit_transform_url(uploaded_url, transform) -> Result<String, String>` :
     - vérifie d'abord `assert_allowed_imagekit_transform(transform)?` (**bloque `e-removedotbg` avec `BILLING_REQUIRED_BLOCKED`**),
     - autorise uniquement `e-bgremove` (10 u), `e-upscale` (5 u), `e-retouch` (5 u),
     - produit `{uploaded_url}?tr={transform},f-png` (ou `&tr=...` si query existante).
   - Téléchargement `GET` (timeout 60 s), vérification magique PNG, décompte exact dans `CreativeQuotaStore` sur succès uniquement, puis `DELETE /v1/files/{file_id}`.

---

## Étape 2 — Cascade Détourage & Nouvelle Action `frame-studio enhance`

### 2.1 Cascade Détourage dans `decompose.rs`
- Nouvelles stratégies acceptées par `frame-studio-decompose.v1.schema.json` :
  - `"auto_cloud_cutout"` : essaie dans l'ordre les moteurs configurés et sous quota : **Cloudinary (`e_background_removal`)** → **ImageKit (`e-bgremove`)** → **Poof** ; si tous sont indisponibles/non configurés, repli propre vers `google_flow_cef` + `native_rust` avec `fallback_reason` détaillé.
  - `"cloudinary_cutout_free"` : appelle uniquement Cloudinary (repli Flow + `native_rust` si échec/non configuré).
  - `"imagekit_cutout_free"` : appelle uniquement ImageKit (repli Flow + `native_rust` si échec/non configuré).
- Sur succès de n'importe quel moteur cloud de détourage : même pipeline éprouvé que `install_poof_cutout` (renommé `install_cloud_cutout`), qui redimensionne si besoin à la taille de la source, reconstruit `clean_plate_v{rev}.png` via `clean_plate_from_alpha_mask`, enregistre `subject_cutout_v{rev}.png`, masque `layer_base` opaque et sauvegarde SQLite.

### 2.2 Nouvelle Action `frame-studio enhance` (`frame-studio-enhance.v1.schema.json`)
```rust
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnhanceFrameRequest {
    pub doc_id: String,
    #[serde(default = "default_enhance_mode")]
    pub mode: String, // "auto_upscale" | "imagekit_upscale" | "imagekit_retouch" | "cloudinary_enhance" | "cloudinary_bg_replace"
    #[serde(default)]
    pub target_layer_id: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>, // requis pour cloudinary_bg_replace (3..=240 chars)
    #[serde(default)]
    pub dry_run: bool,
}
```
- **En `dry_run: true` :** **0 appel réseau**, valide le mode, le prompt, l'existence du document et du fichier source, calcule le coût exact (`estimatedCostLabel`, `providerPlanned`, `remainingQuotaAfter`, `providerConfigured`) et retourne `{ ok: true, dryRun: true, ... }`.
- **En `dry_run: false` :**
  - Exécute le moteur éphémère (avec suppression distante garantie),
  - Sauvegarde `<doc_dir>/enhanced_{mode}_v{rev}.png` (jamais d'écrasement du fichier source original),
  - Si `target_layer_id` est fourni : met à jour `asset_path` de ce calque ; sinon met à jour le calque de fond (`layer_bg_clean` ou `layer_base`) ou ajoute un calque `ImageLayer` si aucun fond n'existe,
  - Recalcule l'overscan (`doc.touch_mutation(true)`), sauvegarde en SQLite et retourne `{ ok: true, dryRun: false, providerUsed, mode, outputPath, cleanedRemote: true, document }`.

---

## Étape 3 — Intégration Connexions Hub (14 Services) & UI v2

1. **Guides `?` (`connections_hub/guides.rs`) :**
   - **`cloudinary`** (`ai_media`, `used_by: ["Frame & Design", "Détourage IA (~250/mois)", "Restauration & Fond IA"]`, `zero_cost_note: "0 € · Sans carte (25 crédits / 30 j · commercial OK)"`, `url: "https://console.cloudinary.com/settings/api-keys"`) :
     1. Créer un compte Cloudinary gratuit (sans carte bancaire).
     2. Ouvrir *Settings → API Keys* (en bas à gauche de la console).
     3. Relever ton **Cloud Name** (en haut), puis copier **API Key** et **API Secret**.
     4. Coller les 3 valeurs ici : chaque image envoyée est supprimée aussitôt après traitement (0 Mo stocké).
   - **`imagekit`** (`ai_media`, `used_by: ["Frame & Design", "Upscale Archives (130/mois)", "Détourage Repli (65/mois)"]`, `zero_cost_note: "0 € · Sans carte (650 Extension Units / mois · plafond dur)"`, `url: "https://imagekit.io/dashboard/developer/api-keys"`) :
     1. Créer un compte ImageKit Forever Free (sans carte bancaire).
     2. Ouvrir *Developer options → API Keys*.
     3. Copier ton **URL-endpoint** (`https://ik.imagekit.io/...`) et ta **Private Key** (`private_...`).
     4. Coller les 2 valeurs ici : chaque image traitée est supprimée aussitôt du DAM (0 Mo stocké).
2. **`ConnectionServiceCard.svelte` & `connectionsHub.svelte.ts` :**
   - Support complet des formulaires `cloudinary` (3 champs `Cloud Name`, `API Key`, `API Secret`) et `imagekit` (2 champs `URL Endpoint https://ik.imagekit.io/...`, `Private Key`) routés vers `studio.frame_studio.cloud_config` (zéro duplication Keyring, confirmation inline en 2 clics sur `Effacer`).
   - Si `ConnectionServiceCard.svelte` dépasse `18 000` o, extraire les champs de formulaire par fournisseur dans `ConnectionKeyFields.svelte` (enregistrer ce fichier dans `parity_contract_tests.rs`).
3. **`FrameDesignInspectorPanel.svelte` & `frameDesignStore.svelte.ts` :**
   - Dans **Moteur 0 € · Zéro IA Locale** :
     - Bouton **Détourage Cloud 0 € (Auto)** (`frameDesign.decompose('auto_cloud_cutout')`, infobulle *« Cascade éphémère : Cloudinary → ImageKit → Poof → Flow/Rust »*),
     - Bouton **Upscale / Restaurer Archive (0 €)** (`frameDesign.enhance('auto_upscale')`, infobulle *« ImageKit e-upscale (130/mois) → Cloudinary e_enhance · 0 Mo stocké »*).
   - Dans le tiroir pliable `<details>` **Fonds Flux & Outils Cloud 0 €** : afficher les soldes compacts Cloudinary (`X / 22 000 tx sur 30 j`) et ImageKit (`X / 620 unités ce mois`), tout en renvoyant la saisie des clés vers **Paramètres → Connexions & Clés API** via le lien existant (focus contextuel sur `cloudinary` / `imagekit`).

---

## Étape 4 — Tests Unitaires Obligatoires (≥ 14 Nouveaux Tests 100 % Hors-Ligne) & Passe Unique de Validation

### 4.1 Tests unitaires dans `src/editing_studio/frame_studio/ephemeral_media_tests.rs` (0 appel réseau)
1. `cloudinary_credentials_validators_enforce_lowercase_cloud_name_and_mask`
2. `imagekit_credentials_validators_require_https_ik_imagekit_io_endpoint`
3. `cloudinary_transform_urls_cover_bg_removal_enhance_and_sanitized_bg_replace`
4. `imagekit_transform_urls_allow_bgremove_upscale_retouch_and_block_removedotbg_with_billing_code`
5. `cloudinary_upload_and_multipart_builders_produce_valid_rfc7578_and_parse_public_id`
6. `imagekit_upload_and_multipart_builders_produce_valid_rfc7578_and_parse_file_id`
7. `cloudinary_polling_retries_on_423_and_420_then_succeeds_on_200_png`
8. `cloudinary_polling_fails_cleanly_after_max_attempts_without_charging_quota`
9. `ephemeral_guard_always_invokes_remote_delete_on_success_and_on_error`
10. `cloudinary_rolling_30d_quota_evicts_old_events_and_enforces_22000_tx_cap`
11. `imagekit_monthly_quota_resets_on_new_month_and_enforces_620_units_cap`
12. `auto_cloud_cutout_cascade_falls_back_cloudinary_to_imagekit_to_poof`
13. `enhance_dry_run_validates_modes_prompts_and_returns_exact_cost_without_network`
14. `enhance_applies_result_to_document_versioned_png_and_preserves_source`

### 4.2 Validation consolidée (Code-Only First → 1 seule passe de vérification)
1. Fichiers protégés (`Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `docs/native-export-unified/*`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`) : **0 modification**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (`0` erreur) + `pnpm build` (code 0).
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` (`0` warning, `0` `#[allow(dead_code)]`, `0` `Command::new` brut).
4. Audit variables CSS Svelte contre `tokens.css` (Sombre & Clair) : `MISSING=0`, `0` couleur hex/rgba en dur.
5. Tests ciblés hors-ligne sur les bons crates (**> 0 tests sur chaque cible**) :
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio frame_studio`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio connections_hub`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli agent_registry`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli schemas`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands`
6. Smoke tests CLI hors-ligne sur le binaire compilé (profil isolé, réseau bloqué) :
   - `connections status` (`totalCount: 14`, inclut `cloudinary` et `imagekit`, `0` secret brut)
   - `connections guide --service cloudinary` et `connections guide --service imagekit`
   - `editing-studio frame-studio probe` (expose `cloudinaryReady`, `imagekitReady`, `cloudinaryTxRemaining`, `imagekitUnitsRemaining`)
   - `editing-studio frame-studio enhance '{"docId":"...","mode":"auto_upscale"}' --dry-run` (ou contrôle propre sur doc de test)
   - `agent search "enhance"` → retourne `cli.editing_studio.frame_studio.enhance`
   - `agent schema frame-studio-enhance.v1`
7. Rédiger `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE5-REPORT.md` (tailles exactes en octets, écarts justifiés, résultats des portes, vérifications manuelles restantes avec de vraies clés Cloudinary/ImageKit) sans commiter avant notre audit final.
