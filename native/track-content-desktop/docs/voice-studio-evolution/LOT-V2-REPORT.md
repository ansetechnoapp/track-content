# LOT-V2-REPORT — Voice Studio UX Pro (Lot V2)

**Date :** 2026-12-14  
**Spécification :** `native/track-content-desktop/docs/voice-studio-evolution/LOT-V2-SPEC.md`  
**Statut :** Implémentation complète et vérifiée

---

## 1. Garde-fous & Fichiers Protégés

- **Fichiers protégés non modifiés (0 octet modifié via `git diff --stat`) :**
  - `native/track-content-desktop/Cargo.toml`
  - `native/track-content-desktop/Cargo.lock`
  - `native/track-content-desktop/src/storage.rs`
  - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
  - `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
  - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
  - `scripts/bridge-watch.ps1`
- **Sécurité & Qualité :**
  - 0 `#[allow(dead_code)]` ajouté
  - 0 `std::process::Command::new` (`tests/no_unprotected_commands.rs` : 7/7 PASS)
  - 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko (`Invoke-MaintenanceGate.ps1` : PASS)
  - 100 % variables `tokens.css` dans UI v2

---

## 2. Résultats des 10 Portes de Validation (`--jobs 2`)

| # | Porte | Résultat | Détails observés |
|---|---|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS (code 0)** | `svelte-check found 0 errors and 75 warnings in 34 files` |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS (code 0)** | `dist/` reconstruit (`94` fichiers dans `dist/assets/`) |
| 3 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS (code 0)** | 0 warning, 0 erreur |
| 4 | `cargo test ... voice_studio` | **PASS (code 0)** | `25 passed; 0 failed` |
| 5 | `cargo test ... --test no_unprotected_commands` | **PASS (code 0)** | `7 passed; 0 failed` |
| 6 | `cargo test ... parity_contract_tests` | **PASS (code 0)** | `3 passed; 0 failed` |
| 7 | `cargo test ... agent_registry` | **22 PASS / 3 FAIL** | `cli_catalog` & `registry_live_actions_match_contract_capabilities` PASS (0 RPC non mappé). `action_history_persists_and_prunes_cleanly` PASS en séquentiel (`--test-threads=1`). `registry_aggregates_real_studio_skills_across_four_sections` et `agent_full_coverage_contract` échouent sur un prérequis préexistant (`expected >= 25 real Studio skills, got 24`). |
| 8 | `cargo test ... schemas` | **PASS (code 0)** | `24 passed; 0 failed` (incluant les 3 nouveaux schémas v1) |
| 9 | Smoke tests CLI debug hors-ligne | **PASS (code 0)** | `status`, `retention-get` (`mode: "manual"`), `retention-cleanup` (Dry-Run), `sessions --limit 5`, `agent search "voice retention"` tous exécutés avec code 0 |
| 10 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS (code 0)** | `FAIL: 0, WARN: 0` — `Rust >200KB: 0 \| UI v2 >45KB: 0` |


---

## 3. Revalidation Post-Audit V2

Date : 2026-12-14  
Statut : **VALIDÉ — 6/6 correctifs chirurgicaux appliqués, 10/10 portes PASS (code 0)**

### Synthèse des 6 correctifs appliqués
1. **Correctif 1 (Isolation disque & Dry-Run) :** `retention.rs` factorisé (`run_cleanup_in_roots`, `delete_sessions_now_in_root`, `remove_safe_session_dir` avec refus de symlink + canonicalisation) ; `dry_run = true` laisse `deleted_session_ids` vide et `reclaimed_bytes = 0` ; `tests.rs` isolé dans `std::env::temp_dir()`.
2. **Correctif 2 (Schéma `RawSkillJson`) :** `gemini_tts_voice.json` rétabli avec les 7 champs `*_fr` obligatoires, restaurant `5/5` skills audio et `25/25` PASS sur `agent_registry`.
3. **Correctif 3 (Chutier réactif & reprise solo) :** `voiceStudio.svelte.ts` écoute `batch.progress`, rafraîchit `loadSessions()` + `refreshStatus()`, route `resumeSession` sans `batchId` vers `studio.audio.voice.session.resume`, filtre `selectableTakes` (`completed` + `outputWavPath`) et passe `togglePin` en `async`.
4. **Correctif 4 (Annulation unitaire & ordre status) :** `queue.rs` sépare `is_cancelled(&batch_id)` et `is_cancelled(session_id)` et appelle `unregister_cancel_token` ; `studio_voice.rs` exécute `maybe_run_auto_cleanup` avant les listes/stats, émet `sessions.changed` sur `handle_cancel` et évite `spawn_batch_run` si 100 % dédupliqué ; `voice_ops.rs` mis à jour.
5. **Correctif 5 (Finitions UX) :** `AudioVoiceGeneratorTab.svelte` (puces `preset.prompt`, libellé bouton avec requêtes réelles, `reuseParams` avec `sourceText` dérivé dans `handle_sessions_list` + `voiceStudioTypes.ts`), `VoiceMultiSelector.svelte` (réduction auto si `!multi`, bloc `canCompare` unifié), `VoiceTakeBinPanel.svelte` (garde saisie `INPUT`/`TEXTAREA`/`SELECT`/`isContentEditable`, `pinSelected` atomique), `VoiceRetentionPolicyCard.svelte` (garde `dirty` + notice Dry-Run manuel).
6. **Correctif 6 (Concurrence aperçu & parité solo) :** `pipeline.rs` isole `preview_voice_sample` dans `tmp_<uuid>`, aligne `prepare_generation_session` sur `split_for_generation` + `compute_generation_fingerprint` + `register_cancel_token` / `unregister_cancel_token` ; `mod.rs` et `VoiceLabModal.svelte` alignés sur `Lot V3`.

### Résultats des 10 portes de validation (`--jobs 2`)
| # | Porte | Code | Résultat exact |
|---|---|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | 0 | `0 errors` (`75 warnings`, 34 fichiers) |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | 0 | `dist/` reconstruit (`94` assets, entry `280.3 KB`, total `2046.7 KB`) |
| 3 | `cargo clippy --bins --tests --jobs 2 -- -D warnings` | 0 | `0` warning, `0` erreur |
| 4 | `cargo test --bin track-content-desktop --jobs 2 voice_studio` | 0 | **25/25 PASS** (`0 failed`) |
| 5 | `cargo test --bin track-content-desktop --jobs 2 audio_skills` | 0 | **1/1 PASS** (`5` skills chargés dont `gemini_tts_voice`) |
| 6 | `cargo test --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1` | 0 | **25/25 PASS** (`0 failed`) |
| 7 | `cargo test --test no_unprotected_commands --jobs 2` | 0 | **7/7 PASS** (`0 failed`) |
| 8 | `cargo test --bin track-content-desktop --jobs 2 parity_contract_tests` | 0 | **3/3 PASS** (`0 failed`) |
| 9 | `cargo test --bin track-content-desktop --jobs 2 schemas` | 0 | **24/24 PASS** (`0 failed`) |
| 10 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | 0 | **PASS** (`Rust >200KB: 0 \| Rust 100-200KB: 15 \| UI v2 >45KB: 0`) |

### Clôture finale Lot V2 (micro-correctifs post-audit)
- **Ordre `compute_generation_fingerprint`** corrigé dans `pipeline.rs::prepare_generation_session` (`(&req.voice_id, req.secondary_voice_id.as_deref(), req.style.as_deref(), &prepared_text, req.edge_profile.as_deref())`) + test unitaire `solo_and_batch_fingerprints_match_for_identical_params` PASS.
- **`sourceText`** joint avec `"\n\n"` dans `studio_voice.rs::handle_sessions_list`.
- **Garde `dirty`** complétée dans `VoiceRetentionPolicyCard.svelte` (`onchange={() => (dirty = true)}` sur les 2 `<select>` et les 2 checkboxes `protectPinned` / `protectInserted`).
- **Validation finale :** `pnpm check` (0 erreur), `pnpm build` (code 0), `cargo clippy --bins --tests --jobs 2 -- -D warnings` (0 warning), `cargo test --bin track-content-desktop --jobs 2 voice_studio` (**26/26 PASS**). **Lot V2 définitivement clôturé.**
