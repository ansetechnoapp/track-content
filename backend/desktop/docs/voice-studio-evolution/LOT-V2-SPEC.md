# LOT-V2-SPEC — Voice Studio UX Pro : Multi-Voix, File d'Attente Non-Bloquante, Chutier Multi-Sélection, Comparaison A/B, Insertion Groupée & Nettoyage Configurable (0 €)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-14  
**Plan parent :** `native/track-content-desktop/docs/voice-studio-evolution/MASTER-PLAN.md`  
**Prérequis validé :** Lot V1 (`src/editing_studio/voice_studio/`, `src/ui_bridge/studio_voice.rs`, `voiceStudio.svelte.ts`, `AudioVoiceGeneratorTab.svelte`, `VoiceLabModal.svelte`)  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/voice-studio-evolution/LOT-V2-REPORT.md`

---

## 0. Inventaire Exact, Garde-fous Stricts & Budgets de Modularité

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(0 octet ajouté — toutes les tables vivent dans `voice_studio.db`)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `scripts/bridge-watch.ps1`

### 0.2 Garde-fous Techniques Obligatoires
1. **Politique 0 € stricte :** 0 appel vers `texttospeech.googleapis.com` ; clonage `replicated` toujours bloqué (`FEATURE_DEFERRED_TIER1`) ; anciens modèles `gemini-2.5-*` / `gemini-3.1-*` rejetés.
2. **Commandes externes 100 % protégées :** 0 `std::process::Command::new` dans `src/editing_studio/voice_studio/` ; utiliser uniquement `crate::system_command::background_command` (`tests/no_unprotected_commands.rs` doit rester 100 % PASS).
3. **Budget de modularité strict :**
   - **0 fichier Rust > 200 Ko** (`204 800` octets).
   - **0 fichier UI v2 > 45 Ko** (`46 080` octets).
   - Plafonds ciblés pour ce lot :
     - `src/editing_studio/voice_studio/mod.rs` < 28 Ko
     - `src/editing_studio/voice_studio/store.rs` < 34 Ko
     - `src/editing_studio/voice_studio/pipeline.rs` < 36 Ko
     - `src/editing_studio/voice_studio/queue.rs` (nouveau) < 26 Ko
     - `src/editing_studio/voice_studio/retention.rs` (nouveau) < 18 Ko
     - `src/ui_bridge/studio_voice.rs` < 28 Ko
     - `src/agent_cli/editing_studio/voice_ops.rs` < 24 Ko
     - `resources/ui-v2/src/lib/voiceStudioTypes.ts` (nouveau) < 8 Ko
     - `resources/ui-v2/src/lib/voiceStudio.svelte.ts` < 24 Ko
     - `resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte` < 22 Ko
     - `resources/ui-v2/src/components/studio/audio/VoiceMultiSelector.svelte` (nouveau) < 18 Ko
     - `resources/ui-v2/src/components/studio/audio/VoiceTakeBinPanel.svelte` (nouveau) < 24 Ko
     - `resources/ui-v2/src/components/studio/code-artefacts/VoiceRetentionPolicyCard.svelte` (nouveau) < 15 Ko
     - `resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte` < 8 Ko
4. **Qualité & Thèmes :** 0 `#[allow(dead_code)]`, 0 warning `cargo clippy --bins --tests -- -D warnings`, 0 erreur `pnpm check`, `dist/` reconstruit via `pnpm build`, **100 % variables CSS issues de `tokens.css`** (compatibilité thèmes Clair & Sombre — aucune couleur hexadécimale ni variable hors `tokens.css`).
5. **Svelte 5 Runes :** toujours utiliser `$state.snapshot(...)` avant tout `structuredClone(...)` ; ne pas réintroduire d'anciennes directives Svelte 4.
6. **100 % API-First / Agent-First :** chaque bouton UI appelle un RPC `studio.audio.voice.*` ayant son équivalent CLI 1:1 dans `editing-studio audio voice ...`, enregistré dans `src/agent_registry/catalog_cli_voice.rs` (0 nouvelle exception dans `ALLOWED_UNMAPPED_RPCS`).

### 0.3 Inventaire des Fichiers Créés & Modifiés

**Nouveaux fichiers (9) :**
1. `native/track-content-desktop/src/editing_studio/voice_studio/queue.rs`
2. `native/track-content-desktop/src/editing_studio/voice_studio/retention.rs`
3. `native/track-content-desktop/schemas/voice-studio-batch-generate-request.v1.schema.json`
4. `native/track-content-desktop/schemas/voice-studio-batch-insert-request.v1.schema.json`
5. `native/track-content-desktop/schemas/voice-studio-retention-policy.v1.schema.json`
6. `native/track-content-desktop/resources/ui-v2/src/lib/voiceStudioTypes.ts`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/VoiceMultiSelector.svelte`
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/VoiceTakeBinPanel.svelte`
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/code-artefacts/VoiceRetentionPolicyCard.svelte`

**Fichiers existants mis à jour chirurgicalement (15) :**
1. `native/track-content-desktop/src/editing_studio/voice_studio/mod.rs`
2. `native/track-content-desktop/src/editing_studio/voice_studio/store.rs`
3. `native/track-content-desktop/src/editing_studio/voice_studio/pipeline.rs`
4. `native/track-content-desktop/src/editing_studio/voice_studio/tests.rs`
5. `native/track-content-desktop/src/ui_bridge/studio_voice.rs`
6. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`
7. `native/track-content-desktop/src/agent_cli/editing_studio/voice_ops.rs`
8. `native/track-content-desktop/src/agent_cli/schemas.rs`
9. `native/track-content-desktop/src/agent_registry/catalog_cli_voice.rs`
10. `native/track-content-desktop/resources/ui-v2/src/lib/voiceStudio.svelte.ts`
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte`
12. `native/track-content-desktop/resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte`
13. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(vérifier `voiceStudio.labOpen` présent dans `externalOverlayActive` + `$effect` CEF ; ne pas toucher si déjà présent)*
14. `native/track-content-desktop/resources/editing-studio/audio-skills/gemini_tts_voice.md`
15. `native/track-content-desktop/resources/editing-studio/audio-skills/gemini_tts_voice.json`

---

## 1. Étape 1 — Calibration Adaptative Gemini 3.8, Empreinte SHA-256 & Découpage Duo (`src/editing_studio/voice_studio/mod.rs`)

### 1.1 Constantes & Seuils de Calibration Automatiques
Ajouter dans `mod.rs` :
```rust
pub const SAFE_NARRATION_MAX_CHUNK_CHARS: usize = 2_600;
pub const DUO_CHUNK_TARGET_CHARS: usize = 1_200;
pub const DUO_MAX_CHUNK_CHARS: usize = 1_800;
pub const AUDITION_RECOMMENDED_MAX_CHARS: usize = 600;
pub const GEMINI_FREE_BATCH_PACING_MS: u64 = 4_000;
pub const MIN_BATCH_PACING_MS: u64 = 2_000;
pub const MAX_BATCH_PACING_MS: u64 = 10_000;
pub const EDGE_BATCH_PACING_MS: u64 = 350;
pub const EDGE_MAX_CONCURRENCY: usize = 2;
pub const MAX_VOICES_PER_BATCH: usize = 10;
pub const GEMINI_RECOMMENDED_AUDITION_VOICES: usize = 6;
```
Conserver `DEFAULT_CHUNK_TARGET_CHARS = 1_800`, `MIN_CHUNK_TARGET_CHARS = 400`, `MAX_CHUNK_TARGET_CHARS = 3_200`, `DEFAULT_PACING_MS = 4_500` pour la rétrocompatibilité des tests V1.

### 1.2 Découpage Adaptatif & Respect des Tours de Parole en Mode Duo
1. Ajouter `pub fn resolve_chunk_target_chars(purpose: GenerationPurpose, mode: VoiceMode, override_chars: Option<usize>) -> usize` :
   - Si `mode == VoiceMode::Duo` : défaut `DUO_CHUNK_TARGET_CHARS` (`1_200`), borné dans `MIN_CHUNK_TARGET_CHARS..=DUO_MAX_CHUNK_CHARS` (`400..=1_800`).
   - Sinon si `purpose == GenerationPurpose::FullNarration` : défaut `DEFAULT_CHUNK_TARGET_CHARS` (`1_800`), borné dans `MIN_CHUNK_TARGET_CHARS..=SAFE_NARRATION_MAX_CHUNK_CHARS` (`400..=2_600`).
   - Sinon (`Audition` / `Segment`) : défaut `DEFAULT_CHUNK_TARGET_CHARS`, borné dans `MIN_CHUNK_TARGET_CHARS..=SAFE_NARRATION_MAX_CHUNK_CHARS`.
2. Ajouter `pub fn split_for_generation(text: &str, provider: VoiceProvider, purpose: GenerationPurpose, mode: VoiceMode, override_chars: Option<usize>) -> Vec<String>` :
   - Si `provider == VoiceProvider::EdgeTts` : retourne `vec![text.trim().to_owned()]` (si non vide).
   - Si `mode == VoiceMode::Duo` : regrouper d'abord par lignes de dialogue (une ligne commençant par `Locuteur 1:`, `Locuteur 2:`, `Speaker 1:`, `Speaker 2:` ouvre un tour de parole) et packer des tours complets jusqu'à `target` sans jamais couper au milieu d'une réplique (repli sur `split_into_quota_safe_chunks` si une seule réplique dépasse `target`).
   - Sinon : appeler `split_into_quota_safe_chunks(text, target)`.

### 1.3 Planificateur & Estimateur Pré-Lancement (`VoiceGenerationPlan`)
Créer les structures sérialisées en `camelCase` :
```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicePlanRequest {
    pub provider: VoiceProvider,
    pub model: Option<String>,
    pub mode: Option<VoiceMode>,
    pub purpose: Option<GenerationPurpose>,
    pub text: String,
    pub voice_ids: Vec<String>,
    pub clean_markdown: Option<bool>,
    pub chunk_target_chars: Option<usize>,
    pub pacing_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGenerationPlan {
    pub provider: String,
    pub model: String,
    pub purpose: GenerationPurpose,
    pub mode: VoiceMode,
    pub voice_count: usize,
    pub char_count: usize,
    pub word_count: usize,
    pub estimated_duration_sec: f64,
    pub chunk_target_chars: usize,
    pub chunks_per_voice: usize,
    pub total_requests: usize,
    pub concurrency: usize,
    pub pacing_ms: u64,
    pub estimated_wait_sec: u64,
    pub audition_text_too_long: bool,
    pub warnings: Vec<String>,
}
```
Règles de calcul de `estimate_generation_plan(&VoicePlanRequest) -> VoiceResult<VoiceGenerationPlan>` :
- `cleaned = clean_script_for_tts(...)` si `clean_markdown.unwrap_or(true)` else `text.trim()`.
- `char_count = cleaned.chars().count()`, `word_count = cleaned.split_whitespace().count()`.
- `estimated_duration_sec = ((char_count as f64) / 15.5).max(if char_count > 0 { 1.0 } else { 0.0 })` (arrondi 1 décimale).
- `voice_count = dedup_non_empty(&req.voice_ids).len().max(1)`.
- `chunks_per_voice = if cleaned.is_empty() { 0 } else { split_for_generation(...).len() }`.
- `total_requests = chunks_per_voice.saturating_mul(voice_count)`.
- `concurrency = match req.provider { VoiceProvider::Gemini => 1, VoiceProvider::EdgeTts => EDGE_MAX_CONCURRENCY }`.
- `pacing_ms = match req.provider { VoiceProvider::Gemini => req.pacing_ms.unwrap_or(GEMINI_FREE_BATCH_PACING_MS).clamp(MIN_BATCH_PACING_MS, MAX_BATCH_PACING_MS), VoiceProvider::EdgeTts => EDGE_BATCH_PACING_MS }`.
- `estimated_wait_sec` : pour Gemini, `total_requests * 6 + total_requests.saturating_sub(1) * (pacing_ms / 1000)` ; pour Edge, `((total_requests + concurrency - 1) / concurrency) * 3`.
- Avertissements (`warnings`) :
  - Si `purpose == Audition && char_count > AUDITION_RECOMMENDED_MAX_CHARS` : `audition_text_too_long = true` + message clair conseillant de tester les 2 premières phrases ou de basculer en *Narration complète*.
  - Si `provider == Gemini && voice_count > GEMINI_RECOMMENDED_AUDITION_VOICES` : avertissement sur la consommation quota Free Tier (`> 6` voix).
  - Si `voice_count > MAX_VOICES_PER_BATCH` : erreur `VoiceError::invalid("Maximum 10 voix par lot.")`.

### 1.4 Empreinte Déterministe SHA-256 (`compute_generation_fingerprint`)
Utiliser `sha2::Sha256` (déjà dans `Cargo.toml`) pour hasher de manière stable les champs normalisés `(provider, model, mode, voice_id, secondary_voice_id, style, cleaned_text, edge_profile, edge_rate_percent, trim_silences_ms, normalize_lufs)` en chaîne hexadécimale 64 caractères.

### 1.5 Export des nouveaux sous-modules
Ajouter `pub mod queue;` et `pub mod retention;` dans `src/editing_studio/voice_studio/mod.rs`.

---

## 2. Étape 2 — Persistance SQLite Enrichie : Lots, Prises Persistantes, Épinglage & Politique de Rétention (`store.rs`)

**Règle absolue : 0 octet modifié dans `src/storage.rs`.** Toutes les évolutions vivent dans `voice_studio.db` via `VoiceStudioStore::init_schema()`.

### 2.1 Nouvelles Colonnes sur `voice_studio_sessions` (Migrations `ALTER TABLE` tolérantes)
Exécuter `let _ = self.conn.execute("ALTER TABLE voice_studio_sessions ADD COLUMN ...", []);` pour :
- `batch_id TEXT`
- `purpose TEXT NOT NULL DEFAULT 'audition'`
- `pinned INTEGER NOT NULL DEFAULT 0`
- `inserted_count INTEGER NOT NULL DEFAULT 0`
- `fingerprint TEXT`
- `display_label TEXT`

Enrichir `VoiceSessionRecord` avec ces 6 champs (`#[serde(default)]` pour compatibilité JSON).

### 2.2 Nouvelles Tables Auto-Initialisées
1. `voice_studio_batches` :
```sql
CREATE TABLE IF NOT EXISTS voice_studio_batches (
    batch_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    composition_id TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    purpose TEXT NOT NULL,
    status TEXT NOT NULL,
    total_items INTEGER NOT NULL,
    completed_items INTEGER NOT NULL,
    failed_items INTEGER NOT NULL,
    pacing_ms INTEGER NOT NULL,
    concurrency INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
```
2. `voice_studio_retention_policy` :
```sql
CREATE TABLE IF NOT EXISTS voice_studio_retention_policy (
    account_id TEXT PRIMARY KEY,
    mode TEXT NOT NULL DEFAULT 'manual',
    retention_days INTEGER NOT NULL DEFAULT 30,
    max_takes_per_project INTEGER NOT NULL DEFAULT 0,
    protect_pinned INTEGER NOT NULL DEFAULT 1,
    protect_inserted INTEGER NOT NULL DEFAULT 1,
    last_auto_cleanup_ms INTEGER NOT NULL DEFAULT 0,
    updated_at_ms INTEGER NOT NULL
);
```
**Défaut impératif :** si aucune ligne n'existe pour `account_id`, `get_retention_policy` retourne `mode = "manual"`, `retention_days = 30`, `max_takes_per_project = 0`, `protect_pinned = true`, `protect_inserted = true`, `last_auto_cleanup_ms = 0`. **Aucune suppression automatique n'a jamais lieu tant que l'utilisateur n'a pas passé `mode` à `"auto"`.**

### 2.3 Nouvelles Méthodes sur `VoiceStudioStore`
1. `pub fn list_sessions_filtered(&self, filter: &SessionListFilter) -> VoiceResult<Vec<VoiceSessionRecord>>` :
   - Filtres optionnels : `project_id: Option<String>`, `provider: Option<String>`, `batch_id: Option<String>`, `pinned_only: bool`, `uninserted_only: bool`, `search: Option<String>`, `limit: usize` (défaut `100`, max `300`).
   - Tri : `pinned DESC, created_at_ms DESC` (ou `created_at_ms DESC` selon `sort`).
2. `pub fn find_completed_by_fingerprint(&self, fingerprint: &str) -> VoiceResult<Option<VoiceSessionRecord>>` : vérifie aussi que `output_wav_path` existe toujours sur disque (`Path::new(p).is_file()`).
3. `pub fn set_session_pinned(&self, session_id: &str, pinned: bool) -> VoiceResult<VoiceSessionRecord>`
4. `pub fn increment_session_inserted(&self, session_id: &str) -> VoiceResult<()>`
5. `pub fn delete_session_row(&self, session_id: &str) -> VoiceResult<Option<VoiceSessionRecord>>`
6. `pub fn mark_orphaned_running_sessions_interrupted(&self) -> VoiceResult<usize>` :
   - Passe toutes les lignes `status IN ('running', 'queued')` à `status = 'interrupted'`, `last_error = 'Interrompue lors de la fermeture précédente : clique sur Reprendre.'` ainsi que les lots `voice_studio_batches` actifs à `'interrupted'`.
   - Appelée une seule fois au démarrage du processus (protégée par `static ORPHAN_RECOVERY_DONE: OnceLock<()>` dans `mod.rs` / `studio_voice.rs`), afin qu'aucune session ne reste jamais bloquée après redémarrage.
7. `pub fn upsert_batch(&self, batch: &VoiceBatchRecord) -> VoiceResult<()>`
8. `pub fn get_batch(&self, batch_id: &str) -> VoiceResult<Option<VoiceBatchRecord>>`
9. `pub fn list_sessions_by_batch(&self, batch_id: &str) -> VoiceResult<Vec<VoiceSessionRecord>>`
10. `pub fn list_recent_batches(&self, limit: usize) -> VoiceResult<Vec<VoiceBatchRecord>>`
11. `pub fn get_retention_policy(&self, account_id: &str) -> VoiceResult<VoiceRetentionPolicy>`
12. `pub fn upsert_retention_policy(&self, policy: &VoiceRetentionPolicy) -> VoiceResult<()>`
13. `pub fn list_all_sessions(&self) -> VoiceResult<Vec<VoiceSessionRecord>>` *(utilisé par `retention.rs`)*

---

## 3. Étape 3 — File d'Attente Multi-Voix, Annulation Réelle, Aperçu 3 s & Insertion Groupée (`queue.rs` + `pipeline.rs`)

### 3.1 Annulation Réelle & Sleep Interruptible (`src/editing_studio/voice_studio/queue.rs`)
1. Registre global de jetons d'annulation :
   - `register_cancel_token(id: &str) -> Arc<AtomicBool>`
   - `request_cancel(id: &str) -> bool`
   - `is_cancelled(id: &str) -> bool`
   - `unregister_cancel_token(id: &str)`
2. Helper `pub fn interruptible_sleep_ms(duration_ms: u64, ids: &[&str]) -> bool` :
   - Découpe `duration_ms` en tranches de `200 ms` ; retourne `true` immédiatement dès qu'un des `ids` (ex. `session_id` ou `batch_id`) est annulé.
3. Intégrer la vérification d'annulation dans `pipeline.rs::execute_session_chunks_inner` :
   - Avant chaque chunk : si `queue::is_cancelled(&session.session_id)` ou si `batch_id` annulé → passer `session.status = "cancelled"`, `session.last_error = Some("Génération annulée par l'utilisateur.")`, sauvegarder dans SQLite et retourner `Err(VoiceError::cancelled())` (ajouter `VoiceErrorKind::Cancelled` + `VoiceError::cancelled()` dans `mod.rs`).
   - Remplacer `std::thread::sleep(...)` (pacing et backoff 429) dans `pipeline.rs` par `queue::interruptible_sleep_ms(...)`.

### 3.2 Génération Multi-Voix en Arrière-Plan (`queue.rs`)
Structure `VoiceBatchGenerateRequest` (`camelCase`) :
- `project_id: Option<String>`, `composition_id: Option<String>`, `provider: VoiceProvider`, `model: Option<String>`, `mode: Option<VoiceMode>`, `purpose: Option<GenerationPurpose>`, `voice_ids: Vec<String>`, `secondary_voice_id: Option<String>`, `text: String`, `style: Option<String>`, `edge_profile: Option<String>`, `edge_rate_percent: Option<i32>`, `clean_markdown: Option<bool>`, `chunk_target_chars: Option<usize>`, `pacing_ms: Option<u64>`, `trim_silences_ms: Option<u64>`, `normalize_lufs: Option<bool>`, `skip_duplicates: Option<bool>`, `user_authorization: Option<String>`.

Flux exact de `prepare_batch_generation(req: &VoiceBatchGenerateRequest) -> VoiceResult<PreparedBatch>` :
1. Nettoyer et dédoublonner `voice_ids` (conserver l'ordre) : exiger `1..=MAX_VOICES_PER_BATCH` (10).
2. Calculer `plan = estimate_generation_plan(...)` et valider le modèle Gemini si `provider == Gemini`.
3. Créer `batch_id = format!("vb_{}", uuid::Uuid::new_v4().simple())`.
4. Pour chaque `voice_id` :
   - Calculer `fingerprint = compute_generation_fingerprint(...)`.
   - Si `req.skip_duplicates == Some(true)` et `store.find_completed_by_fingerprint(&fingerprint)?` trouve une session existante avec WAV valide : enregistrer dans `reused_sessions` sans créer de nouvel appel API.
   - Sinon : préparer une `VoiceSessionRecord` avec `batch_id = Some(batch_id.clone())`, `status = "queued"`, `purpose`, `fingerprint = Some(fingerprint)`, `chunks_json` calculé via `split_for_generation(...)`, et la persister immédiatement dans SQLite.
5. Persister le `VoiceBatchRecord` (`status = "running"` si au moins 1 session en file, sinon `"completed"` si 100 % dédupliqué).
6. Exécution asynchrone `run_prepared_batch(batch_id, on_event)` :
   - **Si `provider == VoiceProvider::Gemini` (Free Tier strict) :**
     - Boucle **séquentielle (1 worker)** sur les sessions `queued` / `paused_quota` / `interrupted`.
     - Entre deux voix (si une voix suivante reste à traiter) : `interruptible_sleep_ms(batch.pacing_ms, &[&batch_id])`.
     - **Gestion critique `HTTP 429` (`RateLimited`) :** les voix déjà terminées restent `completed` et écoutables immédiatement ; la voix courante passe en `paused_quota`, toutes les voix suivantes encore `queued` passent en `paused_quota`, le lot passe en `paused_quota`, et la boucle s'arrête proprement sans gaspiller d'autres requêtes.
     - **Gestion erreur isolée (non-429) :** marque uniquement cette voix en `failed` et continue la voix suivante, puis marque le lot en `partial` si au moins 1 voix a réussi et 1 a échoué.
   - **Si `provider == VoiceProvider::EdgeTts` :**
     - Pool borné à **2 threads maximum** (`EDGE_MAX_CONCURRENCY = 2`) avec `350 ms` de décalage au démarrage de chaque tâche, partageant un index atomique sur la liste de sessions.
   - **Reprise de lot (`prepare_resume_batch` / `run_prepared_batch`) :**
     - Repasse uniquement les sessions `paused_quota` ou `interrupted` du lot en `queued`, ne régénère jamais les sessions déjà `completed`, et relance le même worker.
   - **Annulation (`cancel_target(id)`) :**
     - Fonctionne indifféremment pour un `session_id` (`vs_*`) ou un `batch_id` (`vb_*`). Pour un lot, annule la voix en cours et marque immédiatement toutes les voix encore `queued` en `cancelled`.

### 3.3 Aperçu Rapide 3 s Mis en Cache (`pipeline.rs::preview_voice_sample`)
- Signature : `pub fn preview_voice_sample(provider: VoiceProvider, voice_id: &str, model: Option<&str>) -> VoiceResult<VoiceSamplePreviewResult>`.
- Dossier cache permanent : `voice_studio_media_root().join("voice-previews")`.
- Nom de fichier sanitisé (alphanumérique + `_` + `-` uniquement, anti-path-traversal) : `{provider}_{safe_voice_id}.wav`.
- Si le fichier existe déjà et fait `> 1024` octets : retourne `{ cached: true, wavPath, durationSec, provider, voiceId }` avec **0 requête API**.
- Sinon synthétise la phrase fixe `"Bonjour, voici un court aperçu de cette voix pour votre narration."` (via Edge TTS ou Gemini `gemini-3.8-flash-lite-tts` / `model` en 1 appel), convertit en WAV 48 kHz mono normalisé -14 LUFS dans `voice-previews/`, enregistre le quota si Gemini, et retourne `{ cached: false, wavPath, durationSec, provider, voiceId }`.

### 3.4 Insertion Groupée Multi-Prises sur la Timeline (`pipeline.rs::insert_candidates_batch`)
1. Mettre à jour `insert_candidate_clip(...)` existant pour appeler `let _ = voice_store.increment_session_inserted(session_id);` après sauvegarde réussie de la composition.
2. Ajouter `pub fn insert_candidates_batch(req: &VoiceBatchInsertRequest) -> VoiceResult<Value>` :
   - `layout`: `"sequential"` (défaut) ou `"stacked_tracks"`.
   - `gap_us`: défaut `350_000` µs (350 ms), borné `0..=5_000_000`.
   - `session_ids`: 1 à 20 sessions `completed` possédant un `output_wav_path` valide.
   - Charge la `Composition` une seule fois dans `StudioStore` :
     - **`sequential` :** vérifie/crée la piste `voiceover`, place les clips les uns après les autres à partir de `cursor_us = start_us.max(0)`, en avançant `cursor_us += duration_us + gap_us`.
     - **`stacked_tracks` :** pour l'index `i == 0`, utilise la piste `voiceover` (`muted: false`). Pour `i >= 1`, trouve ou crée une piste dédiée `track_id = format!("voiceover_alt_{i}")`, `name = format!("Voix · {}", short_voice_label(&session.voice_id))`, `muted = true`, `visible = true`, `locked = false`, et place le clip au même `start_us.max(0)`.
   - Chaque clip utilise `import_composition_asset(project_id, &composition.composition_id, Path::new(wav_path), CompositionAssetKind::Audio)`, reçoit `VoiceoverCandidateStatus::Candidate`, `narration_text` et `source_text`.
   - Exécute **une seule validation atomique** `composition.validate()?` puis `studio.save_composition(&composition)?`.
   - Incrémente `inserted_count` pour chaque session insérée et renvoie `{ ok: true, compositionId, layout, insertedCount, clips: [...] }`.

---

## 4. Étape 4 — Politique de Rétention & Nettoyage Disque Configurable (`src/editing_studio/voice_studio/retention.rs`)

### 4.1 Modèles de Données (`camelCase`)
```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRetentionPolicy {
    pub account_id: String,
    pub mode: String,               // "manual" (défaut) | "auto"
    pub retention_days: u32,        // 1..=365, défaut 30
    pub max_takes_per_project: u32, // 0 = illimité, sinon 5..=500
    pub protect_pinned: bool,       // défaut true
    pub protect_inserted: bool,     // défaut true
    pub last_auto_cleanup_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStorageStats {
    pub total_sessions: usize,
    pub completed_sessions: usize,
    pub pinned_sessions: usize,
    pub inserted_sessions: usize,
    pub uninserted_sessions: usize,
    pub total_disk_bytes: u64,
    pub preview_cache_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceCleanupReport {
    pub dry_run: bool,
    pub policy: VoiceRetentionPolicy,
    pub stats_before: VoiceStorageStats,
    pub eligible_session_ids: Vec<String>,
    pub deleted_session_ids: Vec<String>,
    pub skipped_active_ids: Vec<String>,
    pub estimated_reclaim_bytes: u64,
    pub reclaimed_bytes: u64,
    pub orphan_dirs_cleaned: usize,
}
```

### 4.2 Règles de Sécurité Disque Strictes
1. **Jamais de suppression en dehors de `voice-studio-work/` :** avant tout `std::fs::remove_dir_all(&dir)`, canonicaliser `work_root = voice_studio_media_root().join("voice-studio-work")` et vérifier que `dir` est un enfant direct de `work_root` (nom `vs_*`, zéro `..`, zéro lien vers `assets/` de composition, zéro suppression dans `voice-previews/` ni `voice-samples/`).
2. **Jamais de suppression sur une session active :** toute session en statut `"running"` ou `"queued"` est strictement exclue (reportée dans `skipped_active_ids`).
3. **Éligibilité au nettoyage par politique :**
   - Une session est protégée si `(policy.protect_pinned && s.pinned)` ou `(policy.protect_inserted && s.inserted_count > 0)` ou `matches!(s.status.as_str(), "running" | "queued")`.
   - Parmi les sessions non protégées :
     - Critère 1 (période) : `age_ms >= (policy.retention_days as i64) * 86_400_000`.
     - Critère 2 (quota par projet) : si `policy.max_takes_per_project > 0`, grouper par `project_id` trié du plus récent au plus ancien ; au-delà de `max_takes_per_project`, marquer les excédents non protégés comme éligibles.
4. **Suppression manuelle sélective (`delete_sessions_now(session_ids)`) :**
   - Refuse les sessions `running`/`queued` (retournées dans `skippedActiveIds`).
   - Supprime la ligne SQLite et le répertoire `voice-studio-work/{session_id}/` (y compris si la prise était insérée sur une timeline — l'asset copié dans `assets/{uuid}.wav` de la composition reste 100 % intact).
5. **Déclencheur automatique non intrusif (`maybe_run_auto_cleanup(account_id)`) :**
   - Retourne `Ok(None)` immédiatement si `policy.mode != "auto"`.
   - Ne s'exécute qu'au plus une fois toutes les 6 heures (`now_ms - policy.last_auto_cleanup_ms >= 6 * 3_600_000`).

---

## 5. Étape 5 — Parité 100 % Agent-First : 12 Nouvelles Routes RPC / CLI / SSOT & 3 Schémas JSON v1

### 5.1 Schémas JSON v1 (Draft 2020-12, `additionalProperties: false` au niveau racine)
Créer et enregistrer dans `SCHEMAS` de `src/agent_cli/schemas.rs` :
1. `schemas/voice-studio-batch-generate-request.v1.schema.json` : `provider` (`gemini | edge_tts`), `voiceIds` (array string, `minItems: 1`, `maxItems: 10`), `text` (`minLength: 1`), `model?`, `mode?`, `purpose?`, `secondaryVoiceId?`, `style?`, `edgeProfile?`, `edgeRatePercent?`, `cleanMarkdown?`, `chunkTargetChars?`, `pacingMs?`, `trimSilencesMs?`, `normalizeLufs?`, `skipDuplicates?`, `projectId?`, `compositionId?`, `userAuthorization?`.
2. `schemas/voice-studio-batch-insert-request.v1.schema.json` : `projectId`, `compositionId?`, `sessionIds` (array string, `minItems: 1`, `maxItems: 20`), `startUs?`, `layout?` (`sequential | stacked_tracks`), `gapUs?`.
3. `schemas/voice-studio-retention-policy.v1.schema.json` : `mode` (`manual | auto`), `retentionDays?` (`1..=365`), `maxTakesPerProject?` (`0..=500`), `protectPinned?`, `protectInserted?`.

*(Mettre à jour `validate_schema_node` dans `voice_ops.rs` pour valider aussi `items`, `minItems`, `maxItems` sur les tableaux afin que les 3 nouveaux schémas soient validés intégralement !)*

### 5.2 Table de Parité 1:1 (12 Nouvelles Commandes = 22 au Total)

| RPC UI v2 (`src/ui_bridge/studio_voice.rs`) | CLI (`editing-studio audio voice ...`) | ID Registre SSOT (`catalog_cli_voice.rs`) |
| :--- | :--- | :--- |
| `studio.audio.voice.plan` | `plan <request.json>` | `cli.editing_studio.audio.voice.plan` |
| `studio.audio.voice.generate_batch` | `generate-batch <request.json>` | `cli.editing_studio.audio.voice.generate_batch` |
| `studio.audio.voice.batch.resume` | `batch-resume <batch-id>` | `cli.editing_studio.audio.voice.batch_resume` |
| `studio.audio.voice.cancel` | `cancel <session-or-batch-id>` | `cli.editing_studio.audio.voice.cancel` |
| `studio.audio.voice.sessions.list` | `sessions [--project-id ID] [--provider P] [--pinned] [--uninserted] [--limit N]` | `cli.editing_studio.audio.voice.sessions_list` |
| `studio.audio.voice.sessions.pin` | `pin <session-id> [--unpin]` | `cli.editing_studio.audio.voice.sessions_pin` |
| `studio.audio.voice.sessions.delete` | `delete <request.json>` | `cli.editing_studio.audio.voice.sessions_delete` |
| `studio.audio.voice.insert_candidates_batch` | `insert-batch <request.json>` | `cli.editing_studio.audio.voice.insert_candidates_batch` |
| `studio.audio.voice.preview_sample` | `preview <provider> <voice-id>` | `cli.editing_studio.audio.voice.preview_sample` |
| `studio.audio.voice.retention.get` | `retention-get` | `cli.editing_studio.audio.voice.retention_get` |
| `studio.audio.voice.retention.set` | `retention-set <request.json>` | `cli.editing_studio.audio.voice.retention_set` |
| `studio.audio.voice.retention.cleanup` | `retention-cleanup [--apply]` | `cli.editing_studio.audio.voice.retention_cleanup` |

### 5.3 Comportement `handle_status()` et Événements WebSocket (`studio_voice.rs`)
- Au premier appel `handle_status()` du processus : exécuter `mark_orphaned_running_sessions_interrupted()` (via `OnceLock`) et `retention::maybe_run_auto_cleanup(&account_id)` (uniquement si `mode == "auto"`).
- `handle_status()` renvoie toujours `recentSessions` (augmenté à `30` entrées récentes) + `recentBatches` (10 lots récents) + `storageStats` + `retentionPolicy`.
- Diffuser `composition.changed` après `handle_insert_candidates_batch` et `studio.audio.voice.sessions.changed` après pin/delete/cleanup pour une mise à jour instantanée de l'UI.
- Dans `voice_ops.rs` : appeler `notify_composition_changed` après `insert-batch` comme sur `insert-candidate`.

---

## 6. Étape 6 — Refonte UX UI v2 Modulaire (Svelte 5 + 100 % `tokens.css`)

### 6.1 Store `voiceStudioTypes.ts` & `voiceStudio.svelte.ts`
- Déporter toutes les interfaces TypeScript (`VoiceStudioStatus`, `VoiceSessionSummary`, `VoiceBatchSummary`, `VoiceGenerationPlan`, `VoiceRetentionPolicy`, `VoiceStorageStats`, `VoiceCleanupReport`, etc.) dans `resources/ui-v2/src/lib/voiceStudioTypes.ts`.
- Dans `voiceStudio.svelte.ts` (< 24 Ko) :
  - Remplacer le suivi mono-session bloquant (`generating` + `lastResult`) par un suivi multi-tâches réactif :
    - `sessions = $state<VoiceSessionSummary[]>([])` (toutes les prises chargées via `sessions.list`, jamais écrasées par une nouvelle génération).
    - `batches = $state<VoiceBatchSummary[]>([])`
    - `activeSessionIds = $derived(...)` (dérivé de `sessions` en `queued | running`)
    - `hasActiveJobs = $derived(activeSessionIds.length > 0)` (pilote le polling de secours 1,2 s tant qu'au moins une session tourne ; ne bloque JAMAIS l'écoute, la sélection ni la navigation).
    - `selectedSessionIds = $state<string[]>([])` (multi-sélection dans le chutier, avec helpers `toggleSelection`, `selectRange`, `selectAllVisible`, `clearSelection`).
    - `playingSessionId = $state<string | null>(null)` (écoute exclusive : lancer une prise met en pause toute autre prise en cours dans le chutier).
    - `previewCachePaths = $state<Record<string, string>>({})` + `previewLoadingKey = $state<string | null>(null)`.
    - `retentionPolicy = $state<VoiceRetentionPolicy | null>(null)`, `storageStats = $state<VoiceStorageStats | null>(null)`, `lastCleanupReport = $state<VoiceCleanupReport | null>(null)`.
  - Exposer toutes les actions RPC : `planGeneration`, `generateBatch`, `resumeBatch`, `cancelTarget`, `loadSessions`, `togglePin`, `deleteSessions`, `insertCandidatesBatch`, `previewVoiceSample`, `loadRetention`, `saveRetentionPolicy`, `runRetentionCleanup`.

### 6.2 Composant `VoiceMultiSelector.svelte` (Nouveau, < 18 Ko)
- Gère **Solo** (1 voix) et **Multi-voix** (cases à cocher multiples) de façon fluide :
  - En étape `1 · Tester la voix` (`audition`), le mode multi-sélection est actif par défaut (on peut choisir 1 à 10 voix ; avertissement visuel discret au-delà de 6 en Gemini Free Tier).
  - En étapes `2 · Narration complète` et `3 · Timeline / Segment`, sélection mono-voix par défaut avec petite case à cocher optionnelle *Comparer plusieurs voix* (activable sur `segment`).
- Popover recherchable (ou panneau déroulant ancré) :
  - Champ recherche par nom / ton / langue.
  - Filtres rapides : `Toutes`, `Femme`, `Homme`, `Mes voix ★` (en Gemini).
  - Chaque ligne affiche : case à cocher (en multi) ou sélection directe (en solo), nom + genre + ton court, et bouton `▶` **Aperçu 3 s** (appelle `previewVoiceSample`, lit immédiatement l'échantillon mis en cache sans reconsommer de quota).
- Au-dessus / en dessous : **pilules des voix sélectionnées** (`Kore ×`, `Charon ×`, `Callirrhoe ×`) avec bouton `Tout effacer` si > 1.

### 6.3 Refonte `AudioVoiceGeneratorTab.svelte` (< 22 Ko)
1. **Correction des défauts UX relevés :**
   - Séparer visuellement le champ texte *Consigne de jeu* (`<label class="vg-field"><span>Consigne de jeu (optionnelle)</span><input ... /></label>`) sur sa propre ligne, puis en dessous la rangée des puces de préréglages (`Documentary calm`, `Warm storyteller`, etc.) qui injectent `preset.prompt` (et affichent un état `.active` propre sans jamais dupliquer deux boîtes identiques côte à côte).
   - Ajouter `lang="fr"` sur `<textarea>` + petite bascule `Vérif. ortho` (`spellcheck={spellcheckEnabled}`, `false` par défaut dès que le texte contient `<` ou `/`, activable d'un clic) pour supprimer les soulignements rouges parasites sur les balises et `/IPA/`.
   - **Barre d'estimation temps réel** (calculée localement instantanément et confirmée par `studio.audio.voice.plan`) sous la `<textarea>` :
     - Ex. `184 car. · ~12 s · 4 voix sélectionnées = 4 req Gemini (~38 s · 0 €)` ou `Edge TTS · 4 voix (parallèle ×2 · gratuit illimité)`.
     - Si `purpose === 'audition'` et `text.length > 600` : bandeau jaune doux (`tokens.css` `--warning` / `--bg-panel`) avec 2 boutons 1-clic : **Garder les 2 premières phrases** et **Basculer en Narration complète**.
   - Option discrète `Ignorer doublons identiques (0 req)` (`skipDuplicates`).
   - Bouton principal dynamique : `Générer 4 voix en file (4 req · 0 €)` (jamais grisé de façon bloquante par un lot précédent si on veut consulter/annuler le chutier ; empêche uniquement le double-clic pendant la soumission RPC `< 200 ms`).
2. **Intégration `<VoiceTakeBinPanel />` :**
   - Remplace définitivement l'unique carte `lastResult` par `<VoiceTakeBinPanel projectId={effectiveProjectId} compositionId={effectiveCompositionId} defaultStartUs={selectedVoiceClip?.start_us ?? 0} onReuseParams={...} />`.
   - Conserver UNE seule instance `<VoiceLabModal bind:open={voiceStudio.labOpen} ... />`.

### 6.4 Composant `VoiceTakeBinPanel.svelte` (Nouveau, < 24 Ko)
1. **Section « File d'attente en cours »** (visible dès qu'il existe des sessions `queued | running | paused_quota | interrupted`) :
   - Liste chaque voix active avec sa jauge de progression (`En attente`, `Synthèse 1/2`, `Mastering -14 LUFS`, `Pause quota`, `Interrompue`), bouton **Annuler** (unitaire et global pour le lot), et bouton **Reprendre** sur `paused_quota` / `interrupted`.
2. **Section « Prises générées » (Chutier persistant) :**
   - Barre de filtres compacts : `Projet actif` / `Tous les projets`, `Tous moteurs` / `Gemini` / `Edge`, `★ Épinglées`, `Non insérées`, + compteur `N prises`.
   - Sélection multiple complète :
     - Case globale `Tout sélectionner (N)` + case sur chaque carte.
     - Support **`Maj+Clic`** pour sélectionner une plage continue de cartes.
   - **Barre d'actions groupées** (visible dès `selectedCount >= 1`) :
     - `Insérer à la suite` (appelle `insertCandidatesBatch(..., layout: 'sequential', gapUs: 350_000)` + `audio.refresh()`).
     - `Insérer pistes A/B` (appelle `insertCandidatesBatch(..., layout: 'stacked_tracks')` + `audio.refresh()`, empile les voix au même timecode avec pistes 2..N mutées).
     - `Comparer A/B` (ouvre un mini bandeau comparateur intégré dans le chutier permettant de basculer instantanément entre les prises cochées au clic ou touches `1..9`, avec lecture synchronisée / exclusive).
     - `Épingler ★` / `Désépingler`.
     - `Supprimer (N)` (confirmation inline sobre : *"Supprimer N prise(s) du chutier ? Les clips déjà copiés sur la timeline ne sont pas affectés."*).
   - Chaque carte de prise affiche :
     - Case à cocher, bouton étoile `★`, nom de voix + badge fournisseur/modèle (`Gemini Flash 3.8` / `Edge TTS`), extrait du texte/style, horodatage relatif, pastille `Sur timeline (×N)` si `insertedCount > 0`.
     - Lecteur `<audio>` avec écoute exclusive (`onplay` stoppe les autres `<audio>` du chutier) + métriques (`Durée`, `LUFS`, `True Peak`).
     - Actions rapides unitaires : `Insérer`, `Réutiliser`, `Supprimer`.
3. **Pied de panneau discret :**
   - Affiche le statut de rétention courant (`Nettoyage : Manuel` ou `Auto · 30 j`) + bouton `Configurer le nettoyage →` qui bascule vers la vue `code_artefacts` (`studio.setView('code_artefacts')` ou action de navigation Studio officielle — vérifier la méthode exacte dans `Sidebar.svelte` / `StudioAudioView.svelte`).

### 6.5 Carte Nettoyage Configurable dans l'Espace Dédié (`VoiceRetentionPolicyCard.svelte` + `StudioCodeArtefactsView.svelte`)
- Créer `resources/ui-v2/src/components/studio/code-artefacts/VoiceRetentionPolicyCard.svelte` (< 15 Ko) en utilisant strictement les jetons `tokens.css` et les classes harmonisées de `studio-code-artefacts.css`.
- Monter `<VoiceRetentionPolicyCard />` dans `StudioCodeArtefactsView.svelte` (section pliable compacte sous l'en-tête, afin de garder `StudioCodeArtefactsView.svelte` < 8 Ko et ne perturber aucun test existant de `Code & Artefacts`).
- Contenu de la carte :
  - Compteurs live (`voiceStudio.storageStats`) : prises totales, non insérées, épinglées `★`, espace disque occupé (Mo) + cache aperçus.
  - Sélecteur de mode : `Manuel uniquement (recommandé — aucune suppression auto)` vs `Nettoyage automatique périodique`.
  - Si `auto` : sélecteur période (`7`, `14`, `30`, `60`, `90` jours), plafond optionnel par projet (`Illimité`, `10`, `25`, `50`), cases `Protéger les prises épinglées ★` et `Protéger les prises déjà insérées`.
  - Boutons : `Enregistrer la politique`, `Simuler (Dry-Run)` (affiche `X prise(s) éligible(s) · Y Mo libérables`), et `Nettoyer maintenant` (désactivé si 0 éligible, demande confirmation inline avant d'appeler `runRetentionCleanup(true)`).

---

## 7. Étape 7 — Mise à Jour Skills Audio & Contrat de Parité

1. **`resources/editing-studio/audio-skills/gemini_tts_voice.md` & `.json` :**
   - Documenter le workflow V2 : `plan`, `generate-batch` (multi-voix séquentiel 4 s Gemini Free Tier / parallèle ×2 Edge TTS), `insert-batch` (`sequential` et `stacked_tracks` pour comparaison A/B sur timeline), `sessions` / `pin` / `delete`, et `retention-get` / `retention-set` / `retention-cleanup`.
2. **`src/ui_bridge/parity_contract_tests.rs` :**
   - Ajouter les 9 nouveaux fichiers créés au Lot V2 dans `expected_paths`.

---

## 8. Étape 8 — Tests Unitaires Hors-Ligne (`src/editing_studio/voice_studio/tests.rs`)

Ajouter au minimum **10 nouveaux tests unitaires déterministes (0 réseau, 0 écriture hors tempdir)** :
1. `plan_adapts_chunks_and_warns_on_long_audition` (audition > 600 car. → `audition_text_too_long == true`, Gemini concurrency = 1, Edge concurrency = 2).
2. `split_duo_preserves_speaker_turns` (ne coupe jamais au milieu d'une réplique `Locuteur 1:` / `Locuteur 2:`).
3. `fingerprint_is_stable_and_detects_changes` (même entrée → même SHA-256 ; changement voix/style → SHA-256 différent).
4. `store_migrates_v1_sessions_and_persists_pin_and_inserted_count` (vérifie `ALTER TABLE`, `set_session_pinned`, `increment_session_inserted`, `list_sessions_filtered`).
5. `orphan_running_sessions_marked_interrupted_on_recovery` (session `running`/`queued` → `interrupted`, sessions `completed` inchangées).
6. `cancel_token_interrupts_sleep_quickly` (annule un `interruptible_sleep_ms(5_000)` en `< 500 ms`).
7. `batch_preparation_deduplicates_voices_and_respects_max_limit` (dédoublonnage ordre conservé, rejet `> 10` voix, `skip_duplicates` réutilise une prise `completed`).
8. `retention_policy_defaults_to_manual_and_never_auto_deletes` (`mode == "manual"`, `maybe_run_auto_cleanup` ne supprime rien).
9. `retention_cleanup_dry_run_and_apply_respect_pins_inserted_and_active` (protège `pinned`, `inserted_count > 0`, `running`/`queued` ; supprime les anciennes prises non protégées + libère le dossier `voice-studio-work/vs_*` sans toucher les fichiers hors `voice-studio-work/`).
10. `delete_sessions_skips_active_and_removes_completed_work_dir` (refuse `running`, supprime `completed` + dossier disque).

---

## 9. Étape 9 — Portes de Validation Obligatoires (Exécution Séquentielle `--jobs 2`)

Exécuter dans l'ordre exact et consigner tous les résultats (codes retour, compteurs, tailles fichiers) dans `native/track-content-desktop/docs/voice-studio-evolution/LOT-V2-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 voice_studio` → **tous PASS (>= 24 tests)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **100 % PASS**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **100 % PASS**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry` → **100 % PASS (0 RPC non mappé)**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` → **100 % PASS**
9. Smoke tests CLI debug hors-ligne :
   - `editing-studio audio voice status`
   - `editing-studio audio voice retention-get` (confirmer `mode: "manual"`)
   - `editing-studio audio voice retention-cleanup` (Dry-Run sans `--apply`)
   - `editing-studio audio voice sessions --limit 5`
   - `agent search "voice retention"` (confirmer présence SSOT)
10. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (FAIL: 0, WARN: 0)**, 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko, et vérification SHA-256 que les 7 fichiers protégés (§0.1) sont intacts.
