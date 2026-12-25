# LOT-FREE1-SPEC — Cascade STT Cloud 0 € Sans Carte (`cloud_stt/`), Pré-encodage Opus 12 min & Parité CLI/RPC/UI v2

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-24  
**Plan parent :** `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE1-REPORT.md`

---

## 0. Inventaire exact & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock` *(0 nouvelle dépendance — `reqwest = "=0.12.24"` sans feature `multipart`, `base64 = "=0.22.1"`, `keyring = "=3.6.3"`, `serde_json`, `sha2`, `uuid`, `time` sont déjà présents)*
- `native/track-content-desktop/src/storage.rs` *(0 octet ajouté)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/src/editing_studio/workspace/composition_render/*` *(isolation stricte vis-à-vis du chantier `native-export-unified`)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` o) ; `src/editing_studio/auto_captions.rs` (actuellement 30 595 o) doit rester **< 38 000 o** (toute la logique cloud vit dans `src/editing_studio/cloud_stt/`).
- Chaque nouveau fichier sous `src/editing_studio/cloud_stt/` **< 24 000 o**.
- **0 fichier UI v2 > 45 Ko** (`46 080` o) ; `StudioCaptionsPanel.svelte` (actuellement 12 037 o) **< 22 000 o** ; `studioX4.svelte.ts` **< 18 000 o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** brut (`crate::worker::run_scheduled_media_command` et `crate::system_command::background_command` uniquement), **0 appel réseau** dans `cargo test`, **0 couleur hex/rgba codée en dur** dans les nouveaux styles Svelte (`100 %` `tokens.css` Clair & Sombre).

### Nouveaux fichiers à créer (6 modules purs sous `src/editing_studio/cloud_stt/`)
1. `native/track-content-desktop/src/editing_studio/cloud_stt/mod.rs` — Types publics (`SttEnginePreference`, `SttPrivacyMode`, `CloudSttProviderKind`, `CloudSttWord`, `CloudSttTranscript`, `CloudSttProbeSummary`, `CloudSttOptions`), orchestration de la cascade + repli automatique vers le moteur suivant.
2. `native/track-content-desktop/src/editing_studio/cloud_stt/keyring.rs` — Coffre-fort Windows Keyring (`TrackContentDesktop`) pour `groq-api-key:default`, `cf-account-id:default`, `cf-api-token:default` (+ lecture réutilisée de Gemini via `voice_studio::keyring_store::resolve_gemini_api_key("default")`), validation stricte ASCII, masquage `4…4`, jamais de secret brut exposé.
3. `native/track-content-desktop/src/editing_studio/cloud_stt/quota.rs` — Compteur local persistant léger (fichier JSON atomique sous `crate::desktop_data::root()/editing-studio/cloud-stt-quotas.json`, remis à zéro à 00:00 UTC) pour les quotas gratuits vérifiés au 24 déc. 2026 (Gemini 300 RPD / 100K TPM, Groq 100 RPD / 1 800 s par heure / 7 200 s par jour, Cloudflare 10 000 Neurons/j ≈ 214,5 min/j), parsing des en-têtes `x-ratelimit-remaining-requests` / `retry-after`, et verrou strict `BILLING_REQUIRED_BLOCKED`.
4. `native/track-content-desktop/src/editing_studio/cloud_stt/chunker.rs` — Pré-encodage FFmpeg (`run_scheduled_media_command("ffmpeg", ...)`) en **Ogg/Opus 16 kHz mono 32 kbps** (`.ogg`), détection de durée et de silences (`silencedetect`), et découpage déterministe en tranches **≤ 12 min (720 s)** pour Gemini/Groq et **≤ 5 min (300 s)** pour Cloudflare (avec repli chevauchement 2 s si aucun silence n'est trouvé) + recalage exact des offsets temporels (`offset_ms`).
5. `native/track-content-desktop/src/editing_studio/cloud_stt/providers.rs` — Connecteurs HTTP `reqwest::blocking::Client` (timeout 90 s) et parsers JSON purs pour :
   - **Gemini Transcribe 1 (`gemini-transcribe-1`)**
   - **Groq (`whisper-large-v3-turbo`)** avec constructeur `multipart/form-data` en pur Rust (`Vec<u8>`)
   - **Cloudflare Workers AI (`@cf/openai/whisper-large-v3-turbo`)**
6. `native/track-content-desktop/src/editing_studio/cloud_stt/tests.rs` — ≥ 12 tests unitaires **100 % hors-ligne** (0 requête réseau).

### Fichiers existants à modifier (10 fichiers vérifiés sur `HEAD 4639846c`)
1. `native/track-content-desktop/src/editing_studio/mod.rs` — Déclarer `pub mod cloud_stt;`.
2. `native/track-content-desktop/src/editing_studio/auto_captions.rs` — Enrichir `WhisperRuntimeProbe` (rétrocompatible), ajouter `AutoCaptionsRequest` et `generate_auto_captions_v2(...)` qui tente la cascade cloud 0 € avant le repli local `whisper-cli.exe` (sans bloquer sur l'absence de Whisper local quand un moteur cloud est configuré), et conserver intactes les signatures `generate_auto_captions` et `generate_auto_captions_with_options`.
3. `native/track-content-desktop/src/agent_cli/editing_studio/audio_captions.rs` — Ajouter les flags optionnels `--engine`, `--privacy`, `--diarize` sur `captions generate`, et la sous-commande `captions cloud-config`.
4. `native/track-content-desktop/src/ui_bridge/studio_x4_ops.rs` — Supporter `engine`, `privacyMode`, `diarize` dans `handle_captions_generate`, et ajouter le handler `studio.captions.cloud_config` (mappant `BILLING_REQUIRED_BLOCKED` vers le code d'erreur `"billing_required_blocked"` comme `studio_frame_studio.rs`).
5. `native/track-content-desktop/schemas/studio-captions-request.v1.schema.json` — Ajouter les propriétés optionnelles (`engine`, `privacyMode`, `diarize`, `provider`, `apiKey`, `accountId`, `delete`) en gardant `"additionalProperties": false`.
6. `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` — Enregistrer `cli.editing_studio.captions.cloud_config` ↔ `studio.captions.cloud_config` (0 exception dans `ALLOWED_UNMAPPED_RPCS`) et mettre à jour l'aide de `cli.editing_studio.captions.generate`.
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` — Enregistrer les nouveaux fichiers `src/editing_studio/cloud_stt/*.rs` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.
8. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioX4.svelte.ts` — Étendre `WhisperRuntimeProbe` avec `cloudReady`, `cloudProviders`, `recommendedEngine`, ajouter `captionEngine`, `captionPrivacyMode`, `lastEngineUsed`, `cloudConfigSaving` et la méthode `saveCloudSttConfig(...)`.
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte` — Afficher l'état hybride Cloud 0 € / Whisper local, les sélecteurs **Moteur** et **Confidentialité (`Standard` / `Privé ZDR`)**, le badge du dernier moteur utilisé, et le tiroir pliable **Clés Cloud 0 € (Keyring Windows)** (Groq + Cloudflare ; statut lecture seule de Gemini réutilisé depuis Voice Studio).
10. `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md` *(mis à jour après clôture)*.

---

## Étape 1 — Contrats, Cascade de Routage & Garde-fou `BILLING_REQUIRED_BLOCKED` (`cloud_stt/mod.rs` & `quota.rs`)

### 1.1 Enums & Ordre de cascade déterministe (`cloud_stt/mod.rs`)
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SttEnginePreference {
    #[default]
    Auto,
    Gemini,
    Groq,
    Cloudflare,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SttPrivacyMode {
    #[default]
    Standard,
    PrivateZdr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudSttProviderKind {
    GeminiTranscribe1,
    GroqWhisperTurbo,
    CloudflareWhisperTurbo,
}
```
Règle de résolution pure `pub fn resolve_cascade_order(pref: SttEnginePreference, privacy: SttPrivacyMode) -> Vec<CloudSttProviderKind>` :
- `SttEnginePreference::Local` → `vec![]` (va directement sur `whisper-cli.exe`).
- `SttEnginePreference::Auto` + `SttPrivacyMode::Standard` → `[GeminiTranscribe1, GroqWhisperTurbo, CloudflareWhisperTurbo]` (puis repli `whisper-cli.exe` si tous échouent ou ne sont pas configurés).
- `SttEnginePreference::Auto` + `SttPrivacyMode::PrivateZdr` → `[GroqWhisperTurbo, CloudflareWhisperTurbo]` (**Gemini strictement exclu** car hors EEE/UK/CH le Free Tier peut réutiliser les données ; repli final `whisper-cli.exe`).
- `SttEnginePreference::Gemini` + `SttPrivacyMode::PrivateZdr` → retourne une erreur explicite (`"Mode Privé (ZDR) incompatible avec Gemini Free Tier : utilisez Auto, Groq, Cloudflare ou Local."`).
- `SttEnginePreference::Gemini` / `Groq` / `Cloudflare` (mode explicite) → liste à 1 seul élément (pas de bascule silencieuse si l'utilisateur a forcé un fournisseur précis, sauf mention explicite dans le message d'erreur).

### 1.2 Garde-fou `BILLING_REQUIRED_BLOCKED` (`quota.rs`)
Constantes de liste blanche gratuite strictement verrouillées :
- `pub const FREE_GEMINI_STT_MODEL: &str = "gemini-transcribe-1";`
- `pub const FREE_GROQ_STT_MODEL: &str = "whisper-large-v3-turbo";`
- `pub const FREE_CLOUDFLARE_STT_MODEL: &str = "@cf/openai/whisper-large-v3-turbo";`

Fonction pure `pub fn assert_free_stt_model(provider: CloudSttProviderKind, model: &str) -> Result<(), String>` :
- Autorise uniquement `gemini-transcribe-1` (Gemini), `whisper-large-v3-turbo` ou `whisper-large-v3` (Groq), `@cf/openai/whisper-large-v3-turbo` ou `@cf/openai/whisper-tiny-en` ou `@cf/openai/whisper` (Cloudflare).
- Tout autre modèle (ex. `kimi-k2.6`, `deepseek-v4`, modèle Vertex facturé) retourne immédiatement `Err("BILLING_REQUIRED_BLOCKED: Modèle STT '{model}' non autorisé en mode 0 € gratuit.")`.

### 1.3 Suivi proactif des quotas (`quota.rs`)
Plafonds gratuits vérifiés (24 déc. 2026) avec marge de sécurité proactive :
- **Gemini Transcribe 1 :** `300 RPD` (bascule préventive si `remaining <= 5`), `100 000 TPM` (sécurisé par le plafond de tranche 12 min ≈ 20 100 tokens).
- **Groq Whisper Turbo (post-14 déc. 2026) :** `100 RPD`, `1 800 s / heure` (30 min/h), `7 200 s / jour` (2 h/j). Mettre à jour le compteur après chaque réponse ET lire les en-têtes HTTP `x-ratelimit-remaining-requests` et `retry-after` : si `remaining == 0` ou HTTP `429`, poser un `cooldown_until_epoch_sec` et **basculer immédiatement** sur le fournisseur suivant dans la cascade sans réessayer en boucle.
- **Cloudflare Workers AI :** `10 000 Neurons / jour` (coût `whisper-large-v3-turbo` ≈ `46,62 Neurons / min` → `214,5 min / jour`). Refuser préventivement et basculer sur le suivant si l'estimation de la requête dépasserait `9 500 Neurons` cumulés sur la journée UTC courante.
- Persistance : fichier JSON atomique (écriture `.tmp` puis `rename`) dans `crate::desktop_data::root()?.join("editing-studio").join("cloud-stt-quotas.json")` (en tests : `CloudSttQuotaStore::load_from(path)`). Remise à zéro automatique dès que la date UTC (`YYYY-MM-DD`) change.

---

## Étape 2 — Coffre-fort Keyring Windows (`cloud_stt/keyring.rs`)

Calqué exactement sur `src/editing_studio/voice_studio/keyring_store.rs` (`KEYRING_SERVICE = "TrackContentDesktop"`) :
1. **Gemini :** réutilise directement `crate::editing_studio::voice_studio::keyring_store::resolve_gemini_api_key("default")` (aucune duplication d'entrée Keyring).
2. **Groq :** entrée Keyring `groq-api-key:default`, repli variable d'environnement `GROQ_API_KEY`. Validation : ASCII sans espace, 16..=200 caractères.
3. **Cloudflare :** entrées Keyring `cf-account-id:default` (repli `CF_ACCOUNT_ID`, 16..=64 caractères hex/alphanum) et `cf-api-token:default` (repli `CF_API_TOKEN`, 16..=200 caractères ASCII sans espace).
4. Struct de statut sécurisée (zéro secret brut) :
   ```rust
   #[derive(Clone, Debug, Serialize, Deserialize)]
   #[serde(rename_all = "camelCase")]
   pub struct CloudProviderProbe {
       pub id: String,            // "gemini" | "groq" | "cloudflare"
       pub label: String,
       pub configured: bool,
       pub source: String,        // "keyring" | "env_process" | "env_user" | "none"
       pub masked_hint: Option<String>,
       pub zdr_compatible: bool,
       pub model: String,
       pub quota_remaining_hint: String,
       pub in_cooldown: bool,
   }
   ```

---

## Étape 3 — Pré-encodage Opus 32 kbps & Découpe ≤ 12 min (`cloud_stt/chunker.rs`)

1. **Extraction & compression unique via FFmpeg (`run_scheduled_media_command`):**
   - Arguments exacts : `["-y", "-i", source_path, "-vn", "-ar", "16000", "-ac", "1", "-c:a", "libopus", "-b:a", "32k", "-application", "voip", opus_path]`.
   - Repli codec automatique : si `libopus` n'est pas compilé dans le `ffmpeg.exe` embarqué, repli propre vers `["-c:a", "aac", "-b:a", "32k"]` (`.m4a`) ou `libmp3lame` (`32k`, `.mp3`) en détectant la liste d'encodeurs une fois — documenter le codec disponible dans `LOT-FREE1-REPORT.md`.
2. **Planification pure des tranches (`pub fn plan_audio_chunks(total_duration_ms: i64, silence_midpoints_ms: &[i64], max_chunk_ms: i64, fallback_overlap_ms: i64) -> Vec<AudioChunkPlan>`) :**
   - `max_chunk_ms = 720_000` (12 min) pour Gemini & Groq ; `max_chunk_ms = 300_000` (5 min) pour Cloudflare (évite le plafond ~4,2 Mo / 128 Mo Worker).
   - `fallback_overlap_ms = 2_000` (2 s).
   - Si `total_duration_ms <= max_chunk_ms` : 1 seule tranche `[0, total_duration_ms]` (0 découpage FFmpeg supplémentaire).
   - Sinon : cherche le point de silence (`silencedetect` FFmpeg `-af silencedetect=noise=-32dB:d=0.45`) le plus proche entre `65 %` et `100 %` de `max_chunk_ms` depuis le curseur ; s'il n'y en a aucun, coupe à `cursor + max_chunk_ms` et recule le curseur suivant de `fallback_overlap_ms`.
   - Découpe rapide sans ré-encodage (`-ss`, `-t`, `-c copy`) dans le dossier temporaire `TempDirCleanup`.
3. **Fusion & dédoublonnage de frontière (`pub fn merge_chunk_segments(chunks: &[(i64, Vec<CaptionSegment>)]) -> Vec<CaptionSegment>`) :**
   - Ajoute `chunk_offset_us` à chaque segment et dédoublonne proprement tout chevauchement à la jonction des tranches.

---

## Étape 4 — Connecteurs HTTP & Parsers JSON Purs (`cloud_stt/providers.rs`)

Chaque connecteur est scindé en **2 fonctions** : une fonction pure de construction de requête + une fonction pure de parsing de réponse JSON (toutes deux testées hors-ligne), appelées par la fonction HTTP `reqwest::blocking::Client`.

1. **Gemini Transcribe 1 (`gemini-transcribe-1`) :**
   - Endpoint Interactions API `v1beta` : `POST https://generativelanguage.googleapis.com/v1beta/interactions` (en-tête `x-goog-api-key: <api_key>`, `Content-Type: application/json`).
   - Charge utile JSON (reprend `inline_data` base64 pour une tranche ≤ 12 min ≈ 2,75 Mio Ogg/Opus) :
     - `"model": "gemini-transcribe-1"`
     - `"input": [{ "type": "audio", "data": "<base64>", "mime_type": "<audio/ogg|audio/mpeg|audio/mp4>" }]`
     - `"generation_config"` / configuration transcription :
       - **Bug fix obligatoire du 11 déc. 2026 :** imposer systématiquement `"mode": { "type": "verbatim", "timestamp_granularities": ["word"] }` (JAMAIS `smart`, qui casse les timestamps et la diarisation, et JAMAIS sans `"word"`, qui saute la parole après 60 s de silence).
       - `language_code` si différent de `"auto"`.
       - `custom_vocabulary` (optionnel, jusqu'à 100 termes extraits du `ChannelDna` du projet actif si disponible, ex. noms propres SaaS/marques).
       - `diarization`: activé uniquement si `diarize == true` ET durée de tranche `<= 720_000 ms` (`< 15 min` strictement).
   - Parser pur `parse_gemini_transcribe_response(val: &Value, max_chars: usize) -> Result<Vec<CaptionSegment>, String>` : extrait `word_info` (timestamps au mot exacts) et regroupe en `CaptionSegment` propres respectant `max_chars` (avec repli sur le texte/segments si un format alternatif `outputs`/`segments` est retourné).

2. **Groq (`whisper-large-v3-turbo`) :**
   - Endpoint : `POST https://api.groq.com/openai/v1/audio/transcriptions` (`Authorization: Bearer <groq_key>`).
   - Constructeur `multipart/form-data` **en pur Rust** (`pub fn build_groq_multipart_body(boundary: &str, filename: &str, mime_type: &str, audio_bytes: &[u8], model: &str, language: &str, prompt: Option<&str>) -> Vec<u8>`) envoyant `file`, `model = "whisper-large-v3-turbo"`, `response_format = "verbose_json"`, `timestamp_granularities[] = "word"`, `timestamp_granularities[] = "segment"`, `temperature = "0"`, et `language` (si `!= "auto"`).
   - Vérification locale avant envoi : taille de tranche `< 24 * 1024 * 1024` (sous le plafond dur de 25 Mo).
   - Parser pur `parse_groq_verbose_json(val: &Value, max_chars: usize) -> Result<Vec<CaptionSegment>, String>` : utilise en priorité `words[]` (horodatage mot précis) avec repli sur `segments[]`.
   - Lecture des en-têtes `x-ratelimit-remaining-requests` et `retry-after` transmise à `CloudSttQuotaStore`.

3. **Cloudflare Workers AI (`@cf/openai/whisper-large-v3-turbo`) :**
   - Endpoint : `POST https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/@cf/openai/whisper-large-v3-turbo` (`Authorization: Bearer <cf_token>`).
   - Corps JSON : `{ "audio": "<base64>", "task": "transcribe", "language": "<fr|en>" }` (omettre `language` si `"auto"`).
   - Parser pur `parse_cloudflare_whisper_json(val: &Value, max_chars: usize) -> Result<Vec<CaptionSegment>, String>` : lit `result.segments` (ou `result.vtt` / `result.text` en repli) et découpe proprement selon `max_chars`.

---

## Étape 5 — Intégration `auto_captions.rs`, Parité CLI/RPC/SSOT & UI v2

### 5.1 `src/editing_studio/auto_captions.rs`
1. Enrichir `WhisperRuntimeProbe` (en conservant 100 % des champs existants) :
   - `pub cloud_ready: bool`
   - `pub recommended_engine: String` (`"gemini" | "groq" | "cloudflare" | "local" | "none"`)
   - `pub cloud_providers: Vec<CloudProviderProbe>`
2. Ajouter `AutoCaptionsRequest` et `pub fn generate_auto_captions_v2(req: &AutoCaptionsRequest) -> Result<Value, String>` :
   - Résout d'abord la composition et le fichier audio source (`clip_id` → `Voiceover` → 1er audio → 1re vidéo).
   - Si `req.engine != SttEnginePreference::Local`, tente la cascade cloud (`cloud_stt::transcribe_with_cascade(...)`) :
     - Sur succès : enregistre les segments dans la composition (mode `sidecar_only` ou pistes `Légendes Auto`, exactement comme aujourd'hui) et retourne le JSON existant enrichi de :
       - `"engineUsed": "gemini" | "groq" | "cloudflare" | "local"`
       - `"privacyMode": "standard" | "private_zdr"`
       - `"fallbackTrace": [...]` (journal court des tentatives/replis)
     - Si le moteur demandé renvoie `BILLING_REQUIRED_BLOCKED` ou une incompatibilité `PrivateZdr + Gemini`, retourne l'erreur immédiatement sans contournement.
     - Si `req.engine == SttEnginePreference::Auto` et que tous les moteurs cloud configurés sont indisponibles/épuisés (ou aucun configuré) : bascule proprement sur le pipeline local `whisper-cli.exe` existant (et si Whisper local manque aussi, renvoie un message actionnable listant les 2 options : configurer une clé gratuite Groq/Gemini/CF ou installer Whisper local).
3. Conserver `generate_auto_captions(...)` et `generate_auto_captions_with_options(...)` comme wrappers vers `generate_auto_captions_v2` (0 régression sur les appelants existants).

### 5.2 Parité 100 % CLI / JSON-RPC / Schéma / SSOT
1. **CLI (`src/agent_cli/editing_studio/audio_captions.rs`) :**
   - `editing-studio captions generate ... [--engine <auto|gemini|groq|cloudflare|local>] [--privacy <standard|private_zdr>] [--diarize]`
   - `editing-studio captions cloud-config [--provider <groq|cloudflare>] [--api-key <key>] [--account-id <id>] [--delete]` (sans flag de mutation : affiche le statut masqué des 3 fournisseurs + quotas UTC du jour).
2. **JSON-RPC (`src/ui_bridge/studio_x4_ops.rs`) :**
   - `studio.captions.generate` lit en plus `engine`, `privacyMode`/`privacy_mode`, `diarize`. Si l'erreur commence par `BILLING_REQUIRED_BLOCKED`, renvoyer le code `"billing_required_blocked"`.
   - `studio.captions.cloud_config` : lit/enregistre/supprime les clés Groq/Cloudflare dans Windows Keyring et retourne le statut masqué (jamais la clé brute).
3. **Schéma (`schemas/studio-captions-request.v1.schema.json`) :** ajouter `engine`, `privacyMode`, `diarize`, `provider`, `apiKey`, `accountId`, `delete` tout en maintenant `"additionalProperties": false`.
4. **Registre SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Ajouter `cli.editing_studio.captions.cloud_config` ↔ `studio.captions.cloud_config` (avec `studio-captions-request.v1.schema.json`, `R::Write`, `H::None`).
   - Mettre à jour le synopsis de `cli.editing_studio.captions.generate` avec `--engine` et `--privacy`.

### 5.3 Interface UI v2 (`studioX4.svelte.ts` + `StudioCaptionsPanel.svelte`)
1. **`StudioCaptionsPanel.svelte` (< 22 Ko, 100 % `tokens.css` Clair & Sombre) :**
   - Bandeau d'état clair : vert si `cloudReady || whisperProbe?.ready` (indique le moteur recommandé ex. `Cloud 0 € prêt (Gemini)` ou `Whisper local prêt`), avertissement actionnable uniquement si ni cloud ni local n'est prêt.
   - Deux sélecteurs compacts alignés sur le style `.cp-row` existant :
     - **Moteur :** `Auto (Cloud 0 € → Local)` · `Gemini Transcribe 1` · `Groq Whisper Turbo` · `Cloudflare AI` · `Whisper local`
     - **Confidentialité :** `Standard (Gemini → Groq → CF)` · `Privé ZDR (Groq → CF → Local)`
   - Section pliable `<details>` **Clés Cloud 0 € (Keyring Windows)** :
     - Affiche le statut masqué des 3 fournisseurs (Gemini réutilisé automatiquement depuis Voice Studio ; champs mot de passe `Groq API Key`, `Cloudflare Account ID`, `Cloudflare API Token` + boutons `Enregistrer` / `Effacer`).
   - Badge discret après génération : `Dernier moteur : <engineUsed>`.

---

## Étape 6 — Tests Unitaires Obligatoires (100 % Hors-Ligne) & Portes de Validation

### 6.1 ≥ 12 Tests unitaires dans `src/editing_studio/cloud_stt/tests.rs` (0 appel réseau)
1. `cascade_order_standard_starts_with_gemini_then_groq_then_cf`
2. `cascade_order_private_zdr_excludes_gemini`
3. `explicit_gemini_rejects_private_zdr`
4. `billing_guard_blocks_paid_models_with_standard_prefix`
5. `quota_store_persists_resets_on_new_utc_day_and_honors_cooldown`
6. `groq_rate_limit_headers_trigger_proactive_cooldown`
7. `chunk_planner_single_chunk_under_12_min`
8. `chunk_planner_splits_at_silence_and_falls_back_to_2s_overlap`
9. `chunk_merger_applies_offsets_and_deduplicates_boundary`
10. `groq_multipart_builder_produces_valid_rfc7578_payload`
11. `gemini_parser_extracts_word_info_and_enforces_verbatim_word_config`
12. `groq_and_cloudflare_parsers_split_segments_cleanly`

### 6.2 Validation consolidée (Code-Only First → 1 seule passe de vérification)
Après écriture complète du code :
1. Vérifier `git status --short` : aucun fichier protégé (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`, `workspace/composition_render/*`) modifié.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (0 erreur) puis `pnpm --dir native/track-content-desktop/resources/ui-v2 build`.
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` (code 0, 0 warning, 0 `#[allow(dead_code)]`).
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 cloud_stt` + `auto_captions` + `agent_registry` + `parity_contract_tests` + `schemas` + `no_unprotected_commands` (100 % PASS, 0 appel réseau).
5. Smoke tests CLI hors-ligne sur le binaire compilé :
   - `editing-studio captions probe` (retourne `cloudReady`, `cloudProviders`, `recommendedEngine`)
   - `editing-studio captions cloud-config` (retourne les 3 statuts masqués sans secret brut)
   - `agent search "captions cloud"` (retourne `cli.editing_studio.captions.cloud_config`)
6. Rédiger `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE1-REPORT.md` avec les tailles exactes en octets de tous les fichiers créés/modifiés et le résultat des portes.
