# LOT-V2-AUDIT — Audit Architecte Cloud & 6 Correctifs Chirurgicaux Post-V2

Date : 2026-12-14  
Périmètre audité : **20 fichiers** (`LOT-V2-REPORT.md`, `mod.rs`, `store.rs`, `pipeline.rs`, `queue.rs`, `retention.rs`, `tests.rs`, `studio_voice.rs`, `voice_ops.rs`, `catalog_cli_voice.rs`, `parity_contract_tests.rs`, `schemas.rs`, 3 nouveaux schémas v1, `voiceStudioTypes.ts`, `voiceStudio.svelte.ts`, `AudioVoiceGeneratorTab.svelte`, `VoiceMultiSelector.svelte`, `VoiceTakeBinPanel.svelte`, `VoiceRetentionPolicyCard.svelte`, `StudioCodeArtefactsView.svelte`, `gemini_tts_voice.{md,json}`)  
Verdict : **NON VALIDÉ — 6 correctifs chirurgicaux obligatoires (2 critiques, 2 bloquants, 1 haut, 1 moyen) avant clôture définitive du Lot V2 et lancement du Lot W1.**

---

## 0. Garde-fous Absolus Pendant les Corrections

- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/audio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `scripts/bridge-watch.ps1`.
- **Sécurité & hygiène :** `0 #[allow(dead_code)]`, `0 std::process::Command::new` (`tests/no_unprotected_commands.rs` 100 % PASS), `0` appel `texttospeech.googleapis.com`, `0` couleur hexadécimale hors `tokens.css`.
- **Plafonds de taille stricts :** `0` fichier Rust > `204 800` o, `0` fichier UI v2 > `46 080` o (et respect de tous les plafonds ciblés de `LOT-V2-SPEC.md` §0.2).

---

## Correctif 1 (CRITIQUE — Isolation Disque des Tests, Garde Canonicalisée & Dry-Run Exact) — `src/editing_studio/voice_studio/retention.rs` & `tests.rs`

### Problèmes constatés
1. **Effacement de vraies données utilisateur pendant `cargo test` :** `retention_cleanup_dry_run_and_apply_respect_pins_inserted_and_active` s'exécute sur `VoiceStudioStore::open_in_memory()`, mais appelle `retention::run_cleanup(&store, &policy, false)`. Cette fonction exécute `cleanup_orphan_dirs(&remaining)` sur le vrai dossier `Desktop/editing-studio/voice-studio-work/` et **supprime tous les dossiers `vs_*` réels** qui n'existent pas dans la base mémoire de test !
2. **Dry-Run trompeur :** dans `run_cleanup`, la branche `if dry_run` affecte `deleted_session_ids = eligible.clone()` alors qu'en mode simulation aucune prise n'a été supprimée (`deleted_session_ids` doit rester vide `Vec::new()` et `reclaimed_bytes == 0`).
3. **Vérification de chemin insuffisante :** `safe_session_dir()` vérifie la syntaxe du nom et `dir.parent()`, mais ne canonicalise pas le chemin ni ne refuse explicitement les liens symboliques avant `std::fs::remove_dir_all`.

### Correction exacte
1. Dans `src/editing_studio/voice_studio/retention.rs` :
   - Factoriser les racines disque dans des helpers internes testables :
     - `pub(crate) fn run_cleanup_in_roots(store: &VoiceStudioStore, policy: &VoiceRetentionPolicy, dry_run: bool, work_root: &Path, preview_root: &Path) -> VoiceResult<VoiceCleanupReport>`
     - `pub(crate) fn delete_sessions_now_in_root(store: &VoiceStudioStore, session_ids: &[String], work_root: &Path) -> VoiceResult<Value>`
     - `pub fn run_cleanup(...)` et `pub fn delete_sessions_now(...)` délèguent vers `work_root()` (`voice_studio_media_root().join("voice-studio-work")`) et `voice_studio_media_root().join("voice-previews")`.
   - Dans `remove_safe_session_dir(work_root: &Path, session_id: &str) -> u64` :
     - Vérifier `safe_session_dir_in(work_root, session_id)`.
     - Si le dossier existe : refuser tout symlink (`symlink_metadata().is_ok_and(|m| m.file_type().is_symlink())`), canonicaliser `work_root` et `dir`, vérifier `canon_dir.starts_with(&canon_root) && canon_dir != canon_root`, mesurer `dir_size_bytes(&canon_dir)` puis exécuter `std::fs::remove_dir_all(&canon_dir)`.
   - Dans `run_cleanup_in_roots` :
     - Quand `dry_run == true` : **laisser `deleted_session_ids = Vec::new()`** et **`reclaimed_bytes = 0`** (seuls `eligible_session_ids` et `estimated_reclaim_bytes` sont remplis).
     - Appliquer `cleanup_orphan_dirs_in(work_root, &remaining)` uniquement sur `work_root` passé en paramètre (jamais sur la racine globale en dur).
2. Dans `src/editing_studio/voice_studio/tests.rs` :
   - Mettre à jour `retention_cleanup_dry_run_and_apply_respect_pins_inserted_and_active` et `delete_sessions_skips_active_and_removes_completed_work_dir` pour utiliser un dossier temporaire unique (`std::env::temp_dir().join(format!("tc_voice_ret_{}", uuid::Uuid::new_v4().simple()))`, nettoyé en fin de test) via `run_cleanup_in_roots` et `delete_sessions_now_in_root`.
   - Créer réellement les sous-dossiers `vs_eligible/final_voice.wav`, `vs_pinned/final_voice.wav`, `vs_keepable/final_voice.wav` + un fichier sentinelle hors `voice-studio-work/` pour vérifier :
     - `dry.eligible_session_ids == vec!["vs_eligible"]`, **`dry.deleted_session_ids.is_empty()`**, `dry.estimated_reclaim_bytes > 0`, `dry.reclaimed_bytes == 0`, et le dossier `vs_eligible` existe toujours après Dry-Run ;
     - après `dry_run = false` : `applied.deleted_session_ids == vec!["vs_eligible"]`, `applied.reclaimed_bytes > 0`, `vs_eligible` supprimé du disque, `vs_pinned` + fichier sentinelle intacts ;
     - dans `delete_sessions_skips_active_and_removes_completed_work_dir` : `vs_keepable` supprimé du disque et `vs_busy` conservé.

---

## Correctif 2 (CRITIQUE — Restauration du Schéma `RawSkillJson` dans `gemini_tts_voice.json` & Porte `agent_registry` 100 % PASS)

### Problème constaté
Dans `LOT-V2-REPORT.md`, les 2 échecs de Porte 7 (`registry_aggregates_real_studio_skills_across_four_sections` et `agent_full_coverage_contract` : `expected >= 25 real Studio skills, got 24`) ont été attribués à tort à un prérequis préexistant.  
En réalité, `src/editing_studio/audio_skills.rs` désérialise `gemini_tts_voice.json` dans `RawSkillJson` qui exige strictement 7 champs : `id`, `name_fr`, `category_fr`, `summary_fr`, `intent_fr`, `use_when_fr`, `prompt_template_fr`. La réécriture du Lot V2 a supprimé les 6 champs `*_fr`, faisant échouer silencieusement le chargement de `gemini_tts_voice` (ramenant le catalogue audio de 5 à 4 skills, et le total global de 25 à 24).

### Correction exacte
Dans `native/track-content-desktop/resources/editing-studio/audio-skills/gemini_tts_voice.json` :
- Rétablir intégralement les 7 champs obligatoires de `RawSkillJson` (`id`, `name_fr`, `category_fr`, `summary_fr`, `intent_fr`, `use_when_fr`, `prompt_template_fr`) en français, décrivant fidèlement le Voice Studio 0 € Lot V1 + Lot V2 (multi-voix, file séquentielle 4 s Gemini Free Tier / parallèle ×2 Edge TTS, chutier multi-sélection, insertion séquentielle ou pistes A/B, rétention manuelle par défaut), tout en pouvant conserver les métadonnées additionnelles V2 (`models`, `commands`, `schemas`, `pacing_ms`, `concurrency`, `retention_default`).
- Vérifier que :
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 audio_skills` → **PASS** (`5` skills chargés dont `gemini_tts_voice`).
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` → **25/25 PASS (`0 failed`)**.

---

## Correctif 3 (BLOQUANT — Chutier Réactif Temps Réel, Reprise Solo & Sélection Propre) — `resources/ui-v2/src/lib/voiceStudio.svelte.ts`

### Problèmes constatés
1. `initListeners()` n'appelle que `refreshStatus()` sur `studio.audio.voice.completed`, `studio.audio.voice.batch.completed` et `studio.audio.voice.sessions.changed`. Or `refreshStatus()` garde `if (this.sessions.length === 0 && res.recentSessions)` : dès que le chutier contient au moins une prise, **aucun événement WebSocket de fin ou de changement ne rafraîchit `this.sessions`** ! De plus, `'studio.audio.voice.batch.progress'` n'est pas écouté.
2. `resumeSession(sessionId)` tombe sur `await this.resumeBatch(sessionId)` quand `session?.batchId` est absent (`vs_*`), ce qui échoue avec `batch_not_found` au lieu d'appeler `studio.audio.voice.session.resume`.
3. `selectAllVisible()` et `selectRange()` opèrent sur `this.visibleSessions` (qui inclut `queued`, `running`, `failed`, `cancelled`) au lieu des seules prises terminées visibles (`completed` + `outputWavPath`).
4. `togglePin()` lance le RPC en *fire-and-forget* (`void bridge.call(...)`) sans retourner de `Promise`, rendant `pinSelected()` dans `VoiceTakeBinPanel.svelte` non déterministe.

### Correction exacte
Dans `native/track-content-desktop/resources/ui-v2/src/lib/voiceStudio.svelte.ts` :
1. Dans `initListeners()` :
   - Écouter aussi `'studio.audio.voice.batch.progress'` → `void this.loadSessions(); this.ensurePolling();`.
   - Sur `'studio.audio.voice.completed'`, `'studio.audio.voice.batch.completed'` et `'studio.audio.voice.sessions.changed'` → appeler **à la fois** `void this.loadSessions();` et `void this.refreshStatus();`.
2. Corriger `resumeSession(sessionId: string)` :
   ```ts
   async resumeSession(sessionId: string) {
     const session = this.sessions.find((item) => item.sessionId === sessionId);
     if (session?.batchId) {
       await this.resumeBatch(session.batchId);
       return;
     }
     await bridge.call('studio.audio.voice.session.resume', { sessionId });
     await this.loadSessions();
     this.ensurePolling();
   }
   ```
3. Ajouter un dérivé `selectableTakes = $derived.by(() => this.visibleSessions.filter((s) => s.status === 'completed' && Boolean(s.outputWavPath)))` :
   - Utiliser `this.selectableTakes` dans `selectAllVisible()` et `selectRange(sessionId)`.
   - Dans `loadSessions()`, filtrer `this.selectedSessionIds` pour ne garder que les IDs présents dans les sessions `completed` avec `outputWavPath`.
4. Passer `togglePin(sessionId: string, pinned?: boolean, refresh = true): Promise<void>` en `async` (`await bridge.call('studio.audio.voice.sessions.pin', ...)` puis `if (refresh) await this.loadSessions()`).

---

## Correctif 4 (BLOQUANT — Annulation Unitaire vs Lot, Ordre `handle_status`, Broadcast Cancel & Skip Spawn 100 % Dédupliqué) — `queue.rs`, `studio_voice.rs` & `voice_ops.rs`

### Problèmes constatés
1. Dans `queue.rs::run_gemini_worker` :
   - `if is_cancelled(&batch_id) || is_cancelled(session_id)` exécute `break` et annule toutes les voix restantes même lorsque l'utilisateur a annulé **une seule voix** (`session_id`) !
   - Même bug dans `Err(error)` quand `error.kind == VoiceErrorKind::Cancelled` sans que `batch_id` soit annulé.
   - `unregister_cancel_token(session_id)` n'est jamais appelé (fuite dans la `HashMap` globale `CANCEL_TOKENS`).
2. Dans `studio_voice.rs::handle_status()` : `retention::maybe_run_auto_cleanup` est exécuté **après** `list_recent_sessions(30)` et `retention::storage_stats`, renvoyant des sessions déjà supprimées et des stats périmées.
3. Dans `studio_voice.rs::handle_cancel()` : aucun `PushEvent("studio.audio.voice.sessions.changed", ...)` n'est émis.
4. Dans `studio_voice.rs::handle_generate_batch()` : `spawn_batch_run` est lancé même quand `prepared.queued_session_ids.is_empty()` (100 % dédupliqué via `skipDuplicates`).

### Correction exacte
1. Dans `src/editing_studio/voice_studio/queue.rs` :
   - Dans `run_gemini_worker` :
     - Séparer `if is_cancelled(&batch_id)` (marque `pending[index..]` comme `cancelled`, `update_batch_counts`, `break`) de `if is_cancelled(session_id)` (marque uniquement `session_id` comme `cancelled`, `unregister_cancel_token(session_id)`, `update_batch_counts`, **`continue`**).
     - Après `pipeline::run_prepared_session(...)`, appeler `unregister_cancel_token(session_id)`.
     - Dans `Err(error)` : si `matches!(error.kind, VoiceErrorKind::Cancelled)` et `!is_cancelled(&batch_id)`, ne pas toucher aux voix suivantes et continuer (`continue`) ; ne couper le reste du lot qu'en cas de `VoiceErrorKind::RateLimited { .. }` (`paused_quota`) ou `is_cancelled(&batch_id)` (`cancelled`).
     - Dans le pacing inter-voix : `interruptible_sleep_ms(batch.pacing_ms, &[&batch_id])` (veiller uniquement sur `batch_id`, pas sur la `session_id` déjà terminée).
   - Dans `run_edge_worker` : appeler `unregister_cancel_token(&session_id)` après chaque `run_prepared_session`.
2. Dans `src/ui_bridge/studio_voice.rs` (et appel dans `voice_ops.rs`) :
   - Dans `handle_status()` : appeler `maybe_run_auto_cleanup` **avant** `list_recent_sessions(30)`, `list_recent_batches(10)` et `storage_stats`.
   - Dans `handle_cancel(params, events)` : pousser `PushEvent::new("studio.audio.voice.sessions.changed", json!({ "cancelled": target }))`. Mettre à jour l'appel dans `src/agent_cli/editing_studio/voice_ops.rs`.
   - Dans `handle_generate_batch` : appeler `spawn_batch_run` uniquement si `!prepared.queued_session_ids.is_empty()` ; sinon pousser `PushEvent::new("studio.audio.voice.sessions.changed", json!({ "batchId": batch_id, "reused": true }))`.

---

## Correctif 5 (HAUT — 5 Finitions UX Directes) — `AudioVoiceGeneratorTab.svelte`, `VoiceMultiSelector.svelte`, `VoiceTakeBinPanel.svelte`, `VoiceRetentionPolicyCard.svelte`, `store.rs`

### Corrections exactes
1. **`AudioVoiceGeneratorTab.svelte` :**
   - **Puces de style :** cliquer une puce écrit `preset.prompt` dans `stylePrompt` (avec `class:active={stylePrompt === preset.prompt || stylePrompt === preset.label}`), afin d'envoyer la vraie consigne descriptive à Gemini 3.8.
   - **Libellé du bouton principal :** utiliser le vrai nombre de requêtes estimé (`const reqs = serverPlan?.totalRequests ?? localGeminiRequests`) :
     - En Gemini : `Générer ${voiceCount} voix (${reqs} req · 0 €)`
     - En Edge TTS : `Générer ${voiceCount} voix (Edge · gratuit)`
   - **Action `Réutiliser` (`reuseParams`) :** exposer un champ optionnel `sourceText?: string | null` (calculé depuis `chunks_json` dans `VoiceSessionRecord` via `#[serde(default)]` ou dérivé dans `handle_sessions_list` / `sessions` sans alourdir SQLite) et dans `reuseParams(session)` recharger : `provider`, `geminiModel` (si Gemini Flash / Flash-Lite), `purpose` (`audition` | `full_narration` | `segment`), `voiceIds = [session.voiceId]`, `stylePrompt`, et `text = session.sourceText` (si non vide).
2. **`VoiceMultiSelector.svelte` :**
   - Ajouter un `$effect` qui réduit `selected = [selected[0]]` dès que `!multi && selected.length > 1` (évite d'envoyer silencieusement plusieurs voix en `Narration complète`).
   - Fusionner les deux blocs redondants `{#if canCompare && !multiAllowed}` / `{#if multiAllowed && canCompare}` en un seul `{#if canCompare}`.
3. **`VoiceTakeBinPanel.svelte` :**
   - Dans `onKeydown(event)` : ignorer l'événement si `event.target` est un `INPUT`, `TEXTAREA`, `SELECT` ou `isContentEditable` (les touches `1..9` en mode `Comparer A/B` ne doivent jamais bloquer la saisie de chiffres dans la `<textarea>` du script !).
   - Dans `pinSelected()` : `await Promise.all(selectedTakes.map((s) => voiceStudio.togglePin(s.sessionId, target, false))); await voiceStudio.loadSessions();`.
4. **`VoiceRetentionPolicyCard.svelte` :**
   - Ajouter `let dirty = $state(false);` (passé à `true` sur modification des contrôles, remis à `false` dans `save()`) et dans le `$effect`, ne synchroniser les champs depuis `voiceStudio.retentionPolicy` que lorsque `!dirty` (empêche un `refreshStatus()` de fond d'écraser une sélection en cours avant le clic sur `Enregistrer`).
   - En `mode === 'manual'`, préciser sobrement dans la notice Dry-Run que la simulation évalue les prises éligibles à un nettoyage manuel ponctuel (sans activer de purge automatique).

---

## Correctif 6 (MOYEN — Concurrence Aperçu 3 s, Parité Route Solo & Libellé Lot V3) — `pipeline.rs`, `mod.rs`, `VoiceLabModal.svelte`

1. **`src/editing_studio/voice_studio/pipeline.rs` :**
   - Dans `preview_voice_sample` : utiliser un dossier temporaire unique par appel `let call_work = work_dir.join(format!("tmp_{}", uuid::Uuid::new_v4().simple()));` pour `raw_wav` et `edge_preview`, puis nettoyer `let _ = std::fs::remove_dir_all(&call_work);` avant retour (zéro collision si 2 aperçus sont cliqués simultanément).
   - Dans `prepare_generation_session` (route solo `studio.audio.voice.generate`) :
     - Utiliser `super::split_for_generation(&prepared_text, req.provider, purpose, mode, req.chunk_target_chars)` (cohérence Duo et plafonds sûrs).
     - Renseigner `fingerprint: Some(super::compute_generation_fingerprint(...))`.
     - Enregistrer le jeton d'annulation `queue::register_cancel_token(&session_id)` (et `queue::unregister_cancel_token(&session.session_id)` en sortie de `execute_session_chunks`).
2. **`src/editing_studio/voice_studio/mod.rs` & `VoiceLabModal.svelte` :**
   - Mettre à jour le texte de `VoiceError::deferred_tier1()` (`prévu en Lot V3`) et l'onglet `4. Clonage (V3)` de `VoiceLabModal.svelte` pour correspondre exactement à `MASTER-PLAN.md`.

---

## Validation Obligatoire Post-Audit (Séquentielle `--jobs 2`)

Exécuter toutes les portes ci-dessous et ajouter **`## 3. Revalidation Post-Audit V2`** (avec compteurs exacts et tailles fichiers) dans `native/track-content-desktop/docs/voice-studio-evolution/LOT-V2-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 voice_studio` → **100 % PASS (`>= 25` tests, zéro écriture hors tempdir)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 audio_skills` → **100 % PASS (`5` skills dont `gemini_tts_voice`)**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` → **25/25 PASS (`0 failed`)**
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands --jobs 2` → **7/7 PASS**
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
9. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 schemas` → **24/24 PASS**
10. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et les **7 fichiers protégés (§0)** strictement intacts.
