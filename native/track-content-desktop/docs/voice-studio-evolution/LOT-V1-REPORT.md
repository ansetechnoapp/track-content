# Rapport d'implémentation — Lot V1 : Voice Studio Natif 0 €

**Date :** 2026-12-13  
**Statut :** **PASS** — Toutes les portes de l'Étape 4 validées.  
**Politique budgétaire :** 0 € / 0 $ (Google Gemini 3.8 Free Tier AI Studio + Edge TTS local uniquement ; aucun endpoint facturé ; Voice Replication différé en V2).

---

## 1. Conformité aux garde-fous & fichiers protégés

- **Fichiers protégés intacts (0 modification) :**
  - `native/track-content-desktop/Cargo.toml`
  - `native/track-content-desktop/Cargo.lock`
  - `native/track-content-desktop/src/storage.rs`
  - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
  - `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
  - `scripts/bridge-watch.ps1`
- **Plafonds de modularité :**
  - `Rust >200KB: 0` (vérifié par `Invoke-MaintenanceGate.ps1`)
  - `UI v2 >45KB: 0` (vérifié par `Invoke-MaintenanceGate.ps1`)
  - `0 #[allow(dead_code)]` ajouté
  - `100 %` variables `tokens.css` dans `AudioVoiceGeneratorTab.svelte` et `VoiceLabModal.svelte`

---

## 2. Livrables créés / modifiés

### Socle Rust (`src/editing_studio/voice_studio/`)
- `mod.rs` : DTOs publics, 30 voix studio Gemini 3.8, 5 presets de style, découpage macro-blocs `split_into_quota_safe_chunks`, nettoyage Markdown pré-TTS, `status_summary_json()`.
- `keyring_store.rs` : clé Gemini AI Studio par `account_id` dans Windows Keyring (`TrackContentDesktop` / `gemini-api-key:{account_id}`), fallback lecture seule `GEMINI_API_KEY` (processus puis `HKCU\Environment`), masquage strict.
- `store.rs` : persistance SQLite auto-initialisée (`voice_studio.db`, 0 octet dans `src/storage.rs`) avec `voice_studio_profiles`, `voice_studio_library_cache` (TTL 24h), `voice_studio_sessions`, `voice_studio_quota_log`.
- `gemini_client.rs` : client `reqwest::blocking` vers `https://generativelanguage.googleapis.com/v1beta` (`gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts`), Solo/Duo/Multi-parts, `GET/POST/DELETE /v1beta/voices`, garde anti-facturation, détection HTTP 429, encapsulation WAV PCM L16 24 kHz pur Rust.
- `edge_runner.rs` : exécuteur `edge-tts` local gratuit, filtrage strict via `tts_catalog::is_forbidden_voice`, profils `standard`/`narratif`/`dynamique`, support Solo & Duo.
- `pipeline.rs` : orchestrateur Audition / Narration complète / Segment, pacing Free Tier, reprise bloc par bloc, concaténation `ffmpeg` 48 kHz mono, nettoyage silences `> 400 ms`, normalisation `-14.0 LUFS / <= -1.5 dBTP`, import en prise candidate (`VoiceoverCandidateStatus::Candidate`).
- `tests.rs` : 14 tests unitaires hors-ligne.

### Pont RPC, CLI, SSOT & Schémas
- `src/ui_bridge/studio_voice.rs` + `studio_dispatch.rs` + `studio_audio.rs` : 10 routes `studio.audio.voice.*` + push WS `studio.audio.voice.progress` / `completed`.
- `src/agent_cli/editing_studio/voice_ops.rs` + `audio_ops.rs` : 10 sous-commandes `editing-studio audio voice ...` avec garde-fou `userAuthorization` pour Gemini.
- `src/agent_registry/catalog_cli_voice.rs` + `mod.rs` : enregistrement SSOT des 10 commandes `cli.editing_studio.audio.voice.*`.
- `schemas/voice-studio-generate-request.v1.schema.json` & `schemas/voice-studio-design-request.v1.schema.json` enregistrés dans `src/agent_cli/schemas.rs`.

### Interface UI v2
- `src/lib/voiceStudio.svelte.ts` : store Svelte 5 dédié.
- `src/lib/audioTypes.ts` : enrichissement `AudioStatePayload['voice']`.
- `src/components/studio/audio/AudioVoiceGeneratorTab.svelte` : sélecteur Edge TTS / Gemini 3.8, 3 étapes actives, puces expressives `<...>` & `/IPA/`, progression & insertion prise candidate.
- `src/components/studio/audio/VoiceLabModal.svelte` : modale 4 onglets (Clé AI Studio 0 €, Bibliothèque 2 000+, Créer & Remixer, Clonage V2 verrouillé).

---

## 3. Résultats chiffrés — Étape 4

| Porte | Commande | Résultat |
| :--- | :--- | :--- |
| 1a. UI v2 Check | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** (0 erreur) |
| 1b. UI v2 Build | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** (93 assets, `dist/` généré) |
| 2. Rust Clippy | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | **PASS** (0 warning) |
| 3a. Tests `voice_studio` | `cargo test --bin track-content-desktop voice_studio --jobs 2` | **PASS** (**14/14**) |
| 3b. Tests `tts_catalog` | `cargo test --bin track-content-desktop tts_catalog --jobs 2` | **PASS** (**5/5**) |
| 3c. Tests `studio_audio` | `cargo test --bin track-content-desktop studio_audio --jobs 2` | **PASS** (**5/5**) |
| 3d. Tests `agent_registry` | `cargo test --bin track-content-desktop agent_registry --jobs 2` | **PASS** (**25/25**) |
| 3e. Tests `parity_contract_tests` | `cargo test --bin track-content-desktop parity_contract_tests --jobs 2` | **PASS** (**3/3**) |
| 3f. Tests `schemas` | `cargo test --bin track-content-desktop schemas --jobs 2` | **PASS** (**23/23**) |
| 4a. Smoke CLI `status` | `editing-studio audio voice status` | **PASS** (JSON valide, `edgeAvailable: true`, `geminiKeyConfigured: true`, clé masquée) |
| 4b. Smoke CLI `catalog` | `editing-studio audio voice catalog --provider all` | **PASS** (15 voix Edge + 30 voix studio Gemini) |
| 4c. Smoke CLI `agent search` | `agent search "voice"` | **PASS** (10 commandes `cli.editing_studio.audio.voice.*` remontées) |
| 5. Maintenance Gate | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** (`Rust >200KB: 0`, `UI v2 >45KB: 0`, 0 warning) |

---

## 4. Revalidation post-audit V1

- **UI v2 (`AudioVoiceGeneratorTab.svelte`, `VoiceLabModal.svelte`) :**
  - Montage `<VoiceLabModal bind:open={voiceStudio.labOpen} onSelectVoice={(id) => (voiceId = id)} />` avec fermeture `Escape`.
  - Branchement `effectiveProjectId`, `effectiveCompositionId`, `scriptText`, clip sélectionné en étape 3, sélecteur `Locuteur 2` adapté à Edge TTS en mode Duo, aperçu découpage Quota-Safe, bouton `Reprendre` sur session `paused_quota`, `try/catch` autour de `generate()`, `audio.refresh()` après `insertCandidate`, et jetons `tokens.css` (`--accent`, `--bg-panel`, `--bg-surface`, `--error`, `--success`, `--separator`).
- **Rust (`voice_studio/pipeline.rs`, `mod.rs`, `edge_runner.rs`, `keyring_store.rs`, `studio_voice.rs`) :**
  - `insert_candidate_clip()` copie le WAV dans `assets/{uuid}.wav`, calcule le SHA-256, ajoute `CompositionAsset` à `composition.assets`, vérifie/crée la piste `voiceover`, renseigne `source_text` et appelle `composition.validate()?`.
  - `post_process_broadcast()` utilise `loudnorm` 2 passes avec mesure réelle `input_i` / `input_tp`.
  - Tous les appels processus passent par `crate::system_command::background_command`.
  - Vérification PIN du compte actif sur `api_key.save` / `api_key.delete`.
- **Portes exécutées :**
  - `pnpm check` & `pnpm build` : **PASS** (0 erreur, 93 assets)
  - `cargo clippy --bins --tests --jobs 2 -- -D warnings` : **PASS** (0 warning)
  - `cargo test --bin track-content-desktop voice_studio --jobs 2` : **PASS** (**14/14**)
  - `cargo test --test no_unprotected_commands --jobs 2` : **PASS** (**7/7**)
  - `cargo test --bin track-content-desktop parity_contract_tests --jobs 2` : bloqué à la compilation du binaire de test par 3 erreurs préexistantes dans `src/active_planner/verifier_studio_first_tests.rs` (hors périmètre Voice Studio).

---

## 5. Revalidation finale V1

- **UI v2 :**
  - Suppression des 9 balises `<VoiceLabModal ... />` dupliquées dans `AudioVoiceGeneratorTab.svelte` (1 seule conservée en bas du composant).
  - Repli `effectiveScriptText` sur `audio.passages.map((p) => p.text).join('\n\n')`, priorité à `audio.selectedClip` pour `selectedVoiceClip`, et réinitialisation de `secondaryVoiceId` sur `fr-FR-VivienneMultilingualNeural` lors du passage à `edge_tts`.
  - `VoiceLabModal.svelte` : 100 % jetons `tokens.css` (`--separator`, `--bg-panel`, `--bg-surface`, `--accent`, `--accent-fg`, `--error`, `--error-soft`, `--radius-panel`, `--radius-capsule`) et fermeture `Escape` via `<svelte:window>`.
  - `HyperframesStudioWorkspace.svelte` : ajout de `voiceStudio.labOpen` à `overlayOccluding`.
  - `voiceStudio.svelte.ts` : `try/catch` autour de `generate()` et `resumeSession()` pour remettre `generating = false` en cas d'échec RPC.
- **Rust :**
  - `studio_voice.rs` : `ensure_active_account_unlocked()` bloque uniquement si `summary.locked && summary.active_account.has_pin`.
  - `pipeline.rs` : `post_process_broadcast()` lit `output_i` et `output_tp` dans la Passe 2.
- **Portes exécutées :**
  - `pnpm check` & `pnpm build` : **PASS** (0 erreur, 94 assets)
  - `cargo clippy --bins --tests --jobs 2 -- -D warnings` : **PASS** (0 warning)
  - `cargo test --test no_unprotected_commands --jobs 2` : **PASS** (**7/7**)
  - `cargo test --bin track-content-desktop voice_studio --jobs 2` : **PASS** (**14/14**)
  - `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` : **PASS** (`Rust >200KB: 0`, `UI v2 >45KB: 0`)

---

## 6. Clôture définitive V1

- **Import officiel d'asset (`pipeline.rs::insert_candidate_clip`) :**
  - Remplacement de la copie manuelle par `crate::editing_studio::import_composition_asset(project_id, &composition.composition_id, Path::new(wav_path), CompositionAssetKind::Audio)` (placement dans `editing-studio/{projectId}/compositions/{compositionId}/assets/`, SHA-256 et waveform réels) puis ajout à `composition.assets` avant `composition.validate()?`.
- **Persistance des options de session (`store.rs` & `pipeline.rs`) :**
  - Ajout de la colonne `options_json TEXT NOT NULL DEFAULT '{}'` sur `voice_studio_sessions` avec migration tolérante `ALTER TABLE` si la base existe déjà.
  - Persistance et rechargement fidèle dans `resume_session()` de `mode`, `secondary_voice_id`, `edge_profile`, `edge_rate_percent`, `pacing_ms`, `trim_silences_ms` et `normalize_lufs`.
- **Portes exécutées :**
  - `pnpm check` & `pnpm build` : **PASS** (0 erreur, 94 assets)
  - `cargo clippy --bins --tests --jobs 2 -- -D warnings` : **PASS** (0 warning)
  - `cargo test --bin track-content-desktop voice_studio --jobs 2` : **PASS** (**14/14**)
  - `cargo test --test no_unprotected_commands --jobs 2` : **PASS** (**7/7**)
  - `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` : **PASS** sur Workspace Hygiene, Modularity Budget (`Rust >200KB: 0`, `UI v2 >45KB: 0`), Cargo Check (0 erreur) et UI v2 (`pnpm check & build`).
- **Finitions finales :**
  - `voice_ops.rs` : validation `jsonschema::validator_for` contre `schemas/voice-studio-generate-request.v1.schema.json` et `schemas/voice-studio-design-request.v1.schema.json`.
  - `NavigatorWorkspace.svelte` : ajout de `voiceStudio.labOpen` à `externalOverlayActive` et au `$effect` appelant `syncViewport`.
  - `resources/editing-studio/audio-skills/gemini_tts_voice.{md,json}` : mis à jour pour documenter le moteur natif `Studio → Audio → Voix`, la CLI `editing-studio audio voice`, Gemini 3.8 Flash/Flash-Lite Free Tier 0 € et Voice Design/Remix.
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **PASS** (0 erreur, 94 assets).

---

## 7. Clôture définitive post-tc_v1.98.2 (Validation 100 %)

Confirmation : **0 warning** (Clippy / Cargo), **0 erreur**, **0 fichier protégé modifié** (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/audio.svelte.ts`, `scripts/bridge-watch.ps1` intacts).

### Récapitulatif des 10 portes

| # | Porte | Résultat | Détails chiffrés |
|---|---|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** | `svelte-check` : 0 erreur, 75 avertissements dans 34 fichiers (1m 03s) |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** | `vite build` : 94 fichiers dans `dist/assets/` en 28.42s |
| 3 | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | **PASS** | 0 warning, 0 erreur (2m 30s) |
| 4 | `cargo test --bin track-content-desktop voice_studio --jobs 2` | **PASS** | **15/15** (`0 failed`, `1499 filtered out`, 0.43s) |
| 5 | `cargo test --bin track-content-desktop voice_ops --jobs 2` | **PASS** | **1/1** (`0 failed`, `1513 filtered out`, 0.00s) |
| 6 | `cargo test --bin track-content-desktop parity_contract_tests --jobs 2` | **PASS** | **3/3** (`0 failed`, `1511 filtered out`, 0.02s) |
| 7 | `cargo test --test no_unprotected_commands --jobs 2` | **PASS** | **7/7** (`0 failed`, 17.73s) |
| 8 | `cargo build --bin track-content-desktop --jobs 2` | **PASS** | `dev` profile compilé en 2m 27s |
| 9 | Smoke tests CLI (`track-content-desktop.exe`) | **PASS** | `voice status` (Charon migré, clé masquée `AQ.A…oALw`), `voice catalog --provider all` (15 Edge + 30 Gemini + 5 presets), `agent search "voice"` (10 commandes `cli.editing_studio.audio.voice.*`) |
| 10 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** | Hygiene OK (2.9s), Modularity OK (`Rust >200KB: 0`, `Rust 100-200KB: 15`, `UI v2 >45KB: 0`), Clippy OK, UI v2 OK (`94 assets`, `2009,2 KB`, 90.0s) |

### Chemin exact du WAV Charon migré

- Session : `vs_22e53af77b77487fb58cb92246bb121a` (`voiceId`: `Charon`, `status`: `completed`)
- `outputWavPath` : `C:\Users\kevin\.track-content/TrackContent/Desktop\editing-studio\voice-studio-work\vs_22e53af77b77487fb58cb92246bb121a\final_voice.wav`

### Taille en octets des fichiers Voice Studio

| Fichier | Taille (octets) |
|---|---|
| `src/editing_studio/voice_studio/edge_runner.rs` | 7 816 |
| `src/editing_studio/voice_studio/gemini_client.rs` | 13 126 |
| `src/editing_studio/voice_studio/keyring_store.rs` | 5 810 |
| `src/editing_studio/voice_studio/mod.rs` | 19 198 |
| `src/editing_studio/voice_studio/pipeline.rs` | 29 627 |
| `src/editing_studio/voice_studio/store.rs` | 22 378 |
| `src/editing_studio/voice_studio/tests.rs` | 10 721 |
| `src/agent_cli/editing_studio/voice_ops.rs` | 11 691 |
| `src/agent_registry/catalog_cli_voice.rs` | 5 220 |
| `src/ui_bridge/studio_voice.rs` | 15 469 |
| `resources/ui-v2/src/lib/voiceStudio.svelte.ts` | 11 606 |
| `resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte` | 15 375 |
| `resources/ui-v2/src/components/studio/audio/VoiceLabModal.svelte` | 12 556 |
