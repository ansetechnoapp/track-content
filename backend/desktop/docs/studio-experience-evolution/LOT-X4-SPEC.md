# LOT-X4-SPEC — Pack SFX Documentaire CC0 Local, Légendes Automatiques 2-Clics (`whisper-cli.exe`), Audit Droit d'Auteur YouTube & Édition par Transcription Bidirectionnelle

Date : 2026-12-16  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **T14** (Pack SFX Documentaire CC0 procédural + domaine `audio_sfx` dans `StudioCatalog` + `StudioAudioCatalogPanel.svelte`) · **T15** (Légendes automatiques 2-clics sur `whisper-cli.exe` local + styles cinétiques en lot) · **T16** (Audit Droit d'auteur & Monétisation YouTube hors-ligne) · **T17** (Édition par transcription bidirectionnelle avec coupe Ripple audio+vidéo + `StudioCaptionsPanel.svelte`).  
Objectif : **Remplacer les passerelles provisoires des onglets `Son` et `Légendes` par des outils pro 100 % locaux, libres de droits, pilotes pour l'humain et entièrement exposés en CLI/RPC/SSOT pour le petit agent, sans toucher à `text_audio.rs` (173,8 Ko) ni aux 11 fichiers protégés.**

---

## 0. Garde-fous Absolus & Inventaire Exact

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/src/editing_studio/text_audio.rs` *(173 863 o — ne pas alourdir)*
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
- `scripts/bridge-watch.ps1`

### Contraintes transversales obligatoires
- **Zéro subprocess non protégé :** tout appel à `whisper-cli.exe` DOIT passer par `crate::system_command::background_command(...)` et tout appel `ffmpeg` par `crate::worker::run_scheduled_media_command("ffmpeg", ...)` (`tests/no_unprotected_commands.rs` à `7/7 PASS`). **Interdiction absolue de `std::process::Command::new`.**
- **100 % `tokens.css` (Clair & Sombre) :** **0** nouvelle couleur hexadécimale ni `rgba(...)` codée en dur dans UI v2 (`color-mix(in srgb, var(...) X%, transparent)` autorisé).
- **Zéro warning & Zéro code mort :** `pnpm check` = `0 errors and 0 warnings`, `cargo clippy --bins --tests -- -D warnings` = `0 warning`, `0 #[allow(dead_code)]`.
- **Modularité stricte :**
  - `src/editing_studio/sfx_pack.rs` : **`< 18 000` octets**
  - `src/editing_studio/auto_captions.rs` : **`< 24 000` octets**
  - `src/editing_studio/copyright_audit.rs` : **`< 18 000` octets**
  - `src/editing_studio/transcript_edit.rs` : **`< 18 000` octets**
  - `src/ui_bridge/studio_x4_ops.rs` : **`< 16 000` octets**
  - `src/agent_cli/editing_studio/audio_captions.rs` : **`< 16 000` octets**
  - `resources/ui-v2/src/lib/studio/studioX4.svelte.ts` : **`< 9 000` octets**
  - `resources/ui-v2/src/components/studio/StudioAudioCatalogPanel.svelte` : **`< 11 000` octets**
  - `resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte` : **`< 16 000` octets**
  - `resources/ui-v2/src/components/studio/StudioMontageView.svelte` : **`< 20 500` octets**
  - `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`.

### Nouveaux fichiers à créer (12 fichiers)
1. `native/track-content-desktop/src/editing_studio/sfx_pack.rs` *(T14, `< 18 000 o`)*
2. `native/track-content-desktop/src/editing_studio/auto_captions.rs` *(T15, `< 24 000 o`)*
3. `native/track-content-desktop/src/editing_studio/copyright_audit.rs` *(T16, `< 18 000 o`)*
4. `native/track-content-desktop/src/editing_studio/transcript_edit.rs` *(T17, `< 18 000 o`)*
5. `native/track-content-desktop/src/ui_bridge/studio_x4_ops.rs` *(T14–T17 RPC, `< 16 000 o`)*
6. `native/track-content-desktop/src/agent_cli/editing_studio/audio_captions.rs` *(T15–T17 CLI, `< 16 000 o`)*
7. `native/track-content-desktop/schemas/studio-captions-request.v1.schema.json` *(T15)*
8. `native/track-content-desktop/schemas/studio-copyright-audit-request.v1.schema.json` *(T16)*
9. `native/track-content-desktop/schemas/studio-transcript-edit-request.v1.schema.json` *(T17)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioX4.svelte.ts` *(T14–T17 store, `< 9 000 o`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioAudioCatalogPanel.svelte` *(T14 + T16, `< 11 000 o`)*
12. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte` *(T15 + T16 + T17, `< 16 000 o`)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X4-REPORT.md`

---

## 1. Étape 1 (T14) — Pack Local SFX Documentaire CC0 Procédural (`src/editing_studio/sfx_pack.rs`)

Créer `native/track-content-desktop/src/editing_studio/sfx_pack.rs` (`< 18 000 o`) et le déclarer `pub mod sfx_pack;` dans `src/editing_studio/mod.rs`.

### 1.1 Catalogue de 14 SFX Documentaire Pro (100 % CC0 Procédural, 0 bruit TikTok)
Définir `pub struct SfxPresetInfo { pub slug: &'static str, pub category: &'static str, pub title: &'static str, pub subtitle: &'static str, pub duration_sec: f64, pub tags: &'static [&'static str], pub pill: &'static str }` et `pub fn sfx_catalog() -> &'static [SfxPresetInfo]` avec exactement ces 14 entrées réparties en 4 catégories :
- **Transitions :**
  - `whoosh_soft` ("Whoosh Doux", 0.55 s)
  - `whoosh_fast` ("Whoosh Rapide", 0.35 s)
  - `riser_tension` ("Riser Tension", 2.20 s)
- **Impacts & Tension :**
  - `boom_sub` ("Impact Sub-Bass", 1.10 s)
  - `hit_editorial` ("Hit Éditorial", 0.45 s)
  - `glitch_micro` ("Micro-Glitch Data", 0.28 s)
- **UI & Data :**
  - `pop_badge` ("Pop Badge", 0.18 s)
  - `click_ui` ("Clic Interface", 0.09 s)
  - `typewriter_burst` ("Frappe Terminal", 0.65 s)
  - `paper_flip` ("Feuilletage Dossier", 0.42 s)
  - `camera_shutter` ("Déclencheur Photo", 0.25 s)
  - `chime_insight` ("Note Insight", 0.75 s)
- **Ambiances :**
  - `room_tone_doc` ("Room Tone Studio", 4.00 s)
  - `drone_pulse` ("Nappe Grave Pulsée", 4.00 s)

### 1.2 Synthèse WAV PCM 16-bit 48 kHz déterministe (pure Rust, zéro dépendance)
- `pub fn synthesize_sfx_wav_bytes(slug: &str) -> Result<Vec<u8>, String>` :
  - Génère un vrai fichier RIFF/WAVE PCM 16-bit mono 48 000 Hz (en-tête 44 octets exact + échantillons normalisés <= -3 dBFS avec fondu entrée/sortie sans clic).
  - Chaque famille a un profil acoustique distinct (bruit filtré passe-bande balayé pour whoosh/paper_flip, sweep sub-sinus pour boom_sub/riser_tension, impulsions courtes pour click_ui/typewriter_burst/camera_shutter, harmoniques douces pour pop_badge/chime_insight, bruit rose très doux -38 dBFS pour room_tone_doc, drone harmonique modulé pour drone_pulse).
  - Rejette tout `slug` inconnu par `Err(...)`.
- `pub fn materialize_sfx_file(project_id: &str, slug: &str) -> Result<std::path::PathBuf, String>` :
  - Résout le dossier projet via `crate::editing_studio::proxies::resolve_canonical_project_dir(project_id)` (ou helper canonique équivalent ; en tests hors projet existant, accepte un répertoire cible explicite `materialize_sfx_in_dir(dir: &Path, slug: &str)`).
  - Écrit `<project_dir>/media/sfx_cc0/<slug>.wav` si absent ou invalide (`len < 44`), puis retourne le chemin canonique.
- `pub fn apply_sfx_to_composition_in_dir(comp: &mut Composition, cache_dir: &Path, slug: &str, playhead_us: i64) -> Result<String, String>` :
  - Matérialise le WAV dans `cache_dir`, calcule `sha256` et durée exacte en `µs`, ajoute/réutilise le `CompositionAsset` (`CompositionAssetKind::Audio`), crée ou réutilise une piste dédiée `"SFX"`, insère un `AudioClip` (`kind: AudioClipKind::Effect`, `start_us: playhead_us.max(0)`, `gain: 0.85`, `fade_in_us: 10_000`, `fade_out_us: 30_000`), et retourne le `clip_id`.

### 1.3 Intégration directe dans `StudioCatalog` (Lot X3)
1. Dans `src/editing_studio/catalog.rs` et `schemas/studio-catalog-request.v1.schema.json` : ajouter la variante `AudioSfx` (`"audio_sfx"`).
2. Dans `src/editing_studio/catalog_sources.rs` : ajouter `collect_audio_sfx(favorites)` qui expose les 14 SFX (`id: "sfx:<slug>"`, `domain: "audio_sfx"`, `license: "cc0_procedural"`, `duration_sec`).
3. Dans `src/editing_studio/catalog.rs::apply_catalog_item_to_composition` : gérer `if let Some(slug) = item_id.strip_prefix("sfx:")` en appelant `sfx_pack::apply_sfx_to_composition_in_dir(...)` (dossier projet canonique, repli `std::env::temp_dir().join("tc_sfx_cc0")` si le projet n'existe pas sur disque en test unitaire).

---

## 2. Étape 2 (T15) — Flux `Légendes Automatiques` 2-Clics (`src/editing_studio/auto_captions.rs`)

Créer `native/track-content-desktop/src/editing_studio/auto_captions.rs` (`< 24 000 o`) et le déclarer `pub mod auto_captions;` dans `src/editing_studio/mod.rs`.

### 2.1 Découverte Honnête du Runtime Whisper Local (`probe_whisper_runtime`)
- Résoudre sans jamais télécharger quoi que ce soit :
  - Binaire : `WHISPER_CPP_BIN` (si défini et fichier existant), sinon `<repo_or_exe_root>/tools/whisper/Release/whisper-cli.exe`.
  - Modèle principal : `WHISPER_MODEL_PATH`, sinon `models/ggml-base.bin`.
  - Modèle VAD optionnel : `WHISPER_VAD_MODEL_PATH`, sinon `models/ggml-silero-v6.2.0.bin`.
- Retourner `WhisperRuntimeProbe` (`#[serde(rename_all = "camelCase")]`) : `{ ready: bool, binaryPath: Option<String>, modelPath: Option<String>, vadModelPath: Option<String>, missing: Vec<String> }`.

### 2.2 Parseur Pur, Découpage Lisible & 4 Styles Cinétiques
- `pub enum CaptionStylePreset`: `DocClean` (`"doc_clean"`), `KineticYellow` (`"kinetic_yellow"`), `PillAccent` (`"pill_accent"`), `MinimalBottom` (`"minimal_bottom"`).
- `pub struct CaptionSegment { pub start_us: i64, pub end_us: i64, pub text: String }`.
- `pub fn parse_whisper_json_segments(raw_json: &str, max_chars_per_line: usize) -> Result<Vec<CaptionSegment>, String>` :
  - Supporte le format JSON officiel de `whisper-cli.exe --output-json` (`transcription: [{ offsets: { from, to }, text }]`, `from`/`to` en millisecondes).
  - Nettoie les espaces multiples et artefacts `[BLANK_AUDIO]`, ignore les segments vides ou de durée `<= 0`.
  - Si un segment dépasse `max_chars_per_line.clamp(16, 64) * 2` caractères, le découpe proportionnellement au nombre de mots en sous-segments monotones contigus (durée minimale `400_000 µs` par sous-segment).
- `pub fn insert_caption_segments_into_composition(comp: &mut Composition, segments: &[CaptionSegment], style: CaptionStylePreset, offset_us: i64) -> Result<Vec<String>, String>` :
  - Crée ou réutilise une piste dédiée `"Légendes Auto"`.
  - Pour chaque segment, crée un `TextClip` + `TextTreatment` (`role: TextRole::Subtitle`) calibré selon `style` (`DocClean` : bandeau sombre lisible bas d'écran ; `KineticYellow` : gras jaune `#FFD34E` + contour noir épais ; `PillAccent` : pilule cyan accent ; `MinimalBottom` : blanc net + ombre douce).
  - Crée/met à jour les `TextPassage` correspondants dans `comp.text_audio.passages` (`timing_source: TimingSource::Imported`, `source_clip_ids: vec![clip_id]`).
- `pub fn apply_caption_style_batch(comp: &mut Composition, style: CaptionStylePreset, track_id: Option<&str>) -> Result<usize, String>` :
  - Cible tous les `TextClip` de la piste spécifiée (ou de la piste `"Légendes Auto"`, repli tous les clips texte dont le traitement a `role == TextRole::Subtitle`).
  - Met à jour la police/taille/couleur/position de chaque `TextClip` et remplace/insère son `TextTreatment` dans `comp.text_audio.treatments`. Retourne le nombre de clips restylés.

### 2.3 Orchestration 2-Clics (`generate_auto_captions`)
`pub fn generate_auto_captions(project_id: &str, composition_id: Option<&str>, language: &str, style: CaptionStylePreset, max_chars: usize, clip_id: Option<&str>) -> Result<serde_json::Value, String>` :
1. Vérifie `probe_whisper_runtime()` ; si `!probe.ready`, retourne une erreur explicite listant `probe.missing`.
2. Charge la composition cible via `StudioStore::open()?`. Résout le clip source (`clip_id` demandé, sinon premier `AudioClip` de type `Voiceover`, sinon premier `AudioClip`, sinon premier `VideoClip`) et son `CompositionAsset.path` existant sur disque.
3. Convertit l'audio source en WAV 16 kHz mono temporaire via `crate::worker::run_scheduled_media_command("ffmpeg", &args, 128 * 1024)?`.
4. Lance `whisper-cli.exe` via **`crate::system_command::background_command(&binary_path)`** avec `--model <model> --language <lang> --output-json --output-file <tmp_out_base> --no-prints` (ajout `--vad --vad-model <vad>` si disponible), avec `args` uniquement (aucun shell).
5. Lit `<tmp_out_base>.json`, parse via `parse_whisper_json_segments`, insère via `insert_caption_segments_into_composition` (décalé de `source_clip.start_us`), sauvegarde la composition, supprime le dossier temporaire et retourne `{ ok: true, captionCount, clipIds, language, style, composition }`.

---

## 3. Étape 3 (T16) — Audit `Droit d'Auteur & Monétisation YouTube` (`src/editing_studio/copyright_audit.rs`)

Créer `native/track-content-desktop/src/editing_studio/copyright_audit.rs` (`< 18 000 o`) et le déclarer `pub mod copyright_audit;` dans `src/editing_studio/mod.rs`.

- `pub fn audit_composition_copyright(comp: &Composition) -> CopyrightAuditReport` (100 % pur et testable hors-ligne) :
  1. **Analyse pistes audio (`comp.audio_clips`) :**
     - Asset sous `sfx_cc0` ou nom commençant par `sfx_` → **safe** (`CC0 Procédural Local`).
     - Clip avec `voiceover_generation.is_some()` → **info** + `synthetic_disclosure_recommended = true` (`Voix générée par IA — cocher la déclaration contenu modifié/synthétique dans YouTube Studio`).
     - Clip `AudioClipKind::Music` sans marqueur de provenance libre (`cc0`, `pixabay`, `pexels`, `royalty_free`, `local_sfx`) → **warning** (`CODE: MUSIC_LICENSE_UNVERIFIED`, `-18` pts) : *"Musique sans métadonnée libre de droits vérifiée — risque Content ID."*
     - Asset audio marqué `missing` ou chemin vide → **blocker** (`CODE: MISSING_AUDIO_SOURCE`, `-30` pts).
  2. **Analyse visuelle & anti-démonétisation « Contenu Réutilisé / Diaporama Statique » (`comp.video_clips`, `comp.image_clips`) :**
     - Tout `VideoClip` continu `> 8_000_000 µs` (8 s) sans effet visuel ni variation ni texte superposé durant son intervalle → **warning** (`CODE: LONG_UNTRANSFORMED_CLIP`, `-12` pts) : *"Extrait vidéo brut > 8 s sans habillage ni coupe — risque Content ID / Contenu réutilisé."*
     - Si la durée visuelle totale `> 10 s` et que plus de `60 %` provient d'`ImageClip` sans aucune keyframe (`comp.keyframes`) → **warning** (`CODE: STATIC_SLIDESHOW_RISK`, `-20` pts) : *"Plus de 60 % de plans fixes non animés — risque de démonétisation YouTube (contenu répétitif)."*
     - Si un chemin d'asset visuel contient `google_flow`, `flow_`, `imagen`, `ai_gen` → `synthetic_disclosure_recommended = true`.
  3. **Score & Verdict :**
     - `monetization_score = (100 - penalties).clamp(0, 100)`.
     - `verdict = if blocker_count > 0 { "blocked" } else if warning_count > 0 { "review_required" } else { "pass" }`.
- `pub fn run_copyright_audit(project_id: &str, composition_id: Option<&str>) -> Result<CopyrightAuditReport, String>` : ouvre `StudioStore`, charge la composition et exécute `audit_composition_copyright`.

---

## 4. Étape 4 (T17) — Édition par Transcription Bidirectionnelle (`src/editing_studio/transcript_edit.rs`)

Créer `native/track-content-desktop/src/editing_studio/transcript_edit.rs` (`< 18 000 o`) et le déclarer `pub mod transcript_edit;` dans `src/editing_studio/mod.rs` *(sans modifier `text_audio.rs`)*.

- `pub struct TranscriptSegmentView` (`#[serde(rename_all = "camelCase")]`) : `{ clipId, trackId, startUs, endUs, durationUs, text, isFiller, matchedFillers: Vec<String> }`.
- `pub fn list_transcript_segments(comp: &Composition) -> Vec<TranscriptSegmentView>` :
  - Collecte les `TextClip` de sous-titres / légendes (piste `"Légendes Auto"`, `"Légendes CapCut"`, ou clips ayant un `TextTreatment` de rôle `Subtitle`, repli tous les `TextClip` si aucun rôle explicite), triés par `start_us`.
  - Détecte les hésitations courantes (mots entiers insensibles à la casse : `"euh"`, `"hum"`, `"hmm"`, `"bah"`, `"uh"`, `"um"`, `"er"`).
- `pub fn update_transcript_text_in_comp(comp: &mut Composition, clip_id: &str, new_text: &str) -> Result<TranscriptSegmentView, String>` :
  - Met à jour `TextClip.text` ET synchronise tout `TextPassage` dans `comp.text_audio.passages` dont `source_clip_ids` ou `linked_clip_ids` contient `clip_id`.
- `pub fn delete_transcript_segment_ripple_in_comp(comp: &mut Composition, clip_id: &str, ripple_audio_video: bool) -> Result<serde_json::Value, String>` :
  - Trouve le `TextClip` cible (`cut_start = clip.start_us`, `cut_end = clip.start_us + clip.duration_us`, `cut_dur = clip.duration_us`).
  - Supprime ce `TextClip`, son éventuel `TextTreatment` et les `TextPassage` liés.
  - Si `ripple_audio_video == true` et `cut_dur > 0` :
    - Pour chaque piste **non verrouillée** (`!track.locked`), excise l'intervalle `[cut_start, cut_end]` sur `audio_clips`, `video_clips`, `image_clips`, `text_clips` :
      - Clip entièrement dans `[cut_start, cut_end]` → supprimé.
      - Clip entièrement après `cut_end` → `start_us -= cut_dur`.
      - Clip qui chevauche les deux côtés (`start < cut_start && end > cut_end`) → tronqué à gauche (`duration_us = cut_start - start`) + clone de la partie droite déplacée à `start_us = cut_start` avec `source_in_us += (cut_end - start)` (pour `AudioClip` et `VideoClip`) et `duration_us = end - cut_end`.
      - Chevauchement partiel gauche ou droite → rogné proprement (et `source_in_us` ajusté si rognage début) puis décalé si nécessaire.
    - Décale également les `TextPassage` aval (`start_us >= cut_end`) de `-cut_dur`.
  - Retourne `{ ok: true, deletedClipId, cutStartUs, cutEndUs, rippleApplied: ripple_audio_video, shiftedCount }`.

---

## 5. Étape 5 — Parité 100 % Agent-First (Schémas v1 + RPC + CLI + SSOT + Garde-Bail)

1. **Schémas JSON v1 (Draft 2020-12, `additionalProperties: false`, enregistrés dans `src/agent_cli/schemas.rs`) :**
   - Mettre à jour `schemas/studio-catalog-request.v1.schema.json` : ajouter `"audio_sfx"` dans `domain.enum`.
   - Créer `schemas/studio-captions-request.v1.schema.json` (`projectId`, `compositionId`, `language`, `style`, `maxCharsPerLine`, `clipId`, `trackId`).
   - Créer `schemas/studio-copyright-audit-request.v1.schema.json` (`projectId`, `compositionId`).
   - Créer `schemas/studio-transcript-edit-request.v1.schema.json` (`projectId`, `compositionId`, `clipId`, `text`, `ripple`).
2. **Pont RPC `src/ui_bridge/studio_x4_ops.rs` (`< 16 000 o`) + routage dans `src/ui_bridge/handlers/studio_dispatch.rs` :**
   - `studio.sfx.preview` → matérialise le WAV CC0 et retourne `{ ok: true, slug, path, durationSec, license: "cc0_procedural" }`.
   - `studio.captions.probe`
   - `studio.captions.generate` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.captions.style_batch` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.copyright.audit`
   - `studio.transcript.list`
   - `studio.transcript.update` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.transcript.delete_ripple` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
3. **Garde-bail (`src/workspace_leases/guard.rs`) :**
   - Ajouter `"studio.sfx.preview"`, `"studio.captions.probe"`, `"studio.copyright.audit"`, `"studio.transcript.list"` dans `READ_METHODS`.
4. **CLI (`src/agent_cli/editing_studio/audio_captions.rs`, `< 16 000 o`) + routage dans `src/agent_cli/editing_studio.rs` & `src/agent_cli.rs` :**
   - `editing-studio captions probe`
   - `editing-studio captions generate [--language <fr|en|auto>] [--style <doc_clean|kinetic_yellow|pill_accent|minimal_bottom>] [--max-chars <n>] [--clip-id <id>] [--project <id>] [--composition <id>]`
   - `editing-studio captions style-batch --style <preset> [--track-id <id>] [--project <id>] [--composition <id>]`
   - `editing-studio copyright audit [--project <id>] [--composition <id>]`
   - `editing-studio transcript list [--project <id>] [--composition <id>]`
   - `editing-studio transcript edit --clip-id <id> --text <texte> [--project <id>] [--composition <id>]`
   - `editing-studio transcript delete-ripple --clip-id <id> [--ripple <true|false>] [--project <id>] [--composition <id>]`
   *(Résolution automatique de `active_project_id` lorsque `--project` est omis, comme dans `agent_cli/editing_studio/catalog.rs`.)*
5. **Registre SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer les **7 actions CLI** (`cli.editing_studio.captions.probe`, `.generate`, `.style_batch`, `cli.editing_studio.copyright.audit`, `cli.editing_studio.transcript.list`, `.edit`, `.delete_ripple`) avec leurs schémas, tags FR/EN et `rpc_method` correspondants (`agent_registry` tests à `0 failed`).
6. **Tests unitaires hors-ligne obligatoires (minimum 12 nouveaux tests) :**
   - `sfx_pack.rs` (3 tests), `auto_captions.rs` (3 tests), `copyright_audit.rs` (3 tests), `transcript_edit.rs` (3 tests).

---

## 6. Étape 6 — Interface UI v2 (`Son` & `Légendes` CapCut-Grade, 100 % `tokens.css`)

1. **Store `resources/ui-v2/src/lib/studio/studioX4.svelte.ts` (`< 9 000 o`) :**
   - État `$state` : `whisperProbe`, `captionGenerating`, `captionStyle`, `captionLanguage`, `transcriptSegments`, `copyrightReport`, `copyrightLoading`, `previewingSlug`, `error`.
   - Méthodes : `previewSfx(slug)` (appelle `studio.sfx.preview` puis lit via un seul `HTMLAudioElement` sur `bridge.mediaUrl(path)`), `probeWhisper()`, `generateCaptions()`, `applyCaptionStyleBatch(style)`, `refreshTranscript()`, `updateTranscriptText(clipId, text)`, `deleteTranscriptRipple(clipId, ripple)`, `runCopyrightAudit()`.
2. **Composant `StudioAudioCatalogPanel.svelte` (`< 11 000 o`, 100 % `tokens.css`) :**
   - Monte `<StudioCatalogBrowser domain="audio_sfx" title="Son & SFX CC0" subtitle="14 bruitages documentaires 100 % locaux et libres" workshopView="audio_workshop" workshopLabel="Atelier Audio & Mixage" />`.
   - Barre supérieure compacte d'actions audio : **Écouter aperçu**, **Voice Studio** (`app.openStudioView('audio_workshop')`), **Silences** (`studio.analyzeClipSilences()`), et raccourci **Audit Droits** (bascule sur l'onglet `Légendes` → sous-onglet Droits ou lance l'audit direct avec pastille score).
3. **Composant `StudioCaptionsPanel.svelte` (`< 16 000 o`, 100 % `tokens.css`) :**
   - 3 sous-onglets segmentés compacts : **`Auto (2 clics)`** · **`Transcription`** · **`Droits YouTube`**.
   - **Auto (2 clics) :** statut honnête `whisperProbe` (`Whisper local prêt` ou fichiers manquants), sélecteur langue (`Français` / `Anglais` / `Auto`), 4 cartes de style (`Doc Propre`, `Cinétique Jaune`, `Pilule Accent`, `Minimal Bas`), bouton primaire **`Générer les légendes`** + bouton secondaire **`Appliquer le style en lot`**.
   - **Transcription :** liste des segments éditables ; clic sur le timecode → `studio.seek(seg.startUs)` ; saisie inline du texte (sauvegarde sur `Enter`/`onblur`) ; badge `Hésitation` sur `seg.isFiller` ; bouton **`Couper (Ripple)`** qui excise texte + audio + vidéo en 1 clic.
   - **Droits YouTube :** bouton **`Auditer la monétisation`**, jauge score `0–100`, bannière claire si `syntheticDisclosureRecommended` (rappel case YouTube Studio), liste des alertes avec saut direct au timecode (`studio.seek(finding.startUs)`).
4. **Câblage `StudioMontageView.svelte` (`< 20 500 o`) & Parité :**
   - Remplacer `<StudioDomainBridgeCard domain="audio" />` par `<StudioAudioCatalogPanel />` et `<StudioDomainBridgeCard domain="captions" />` par `<StudioCaptionsPanel />` (conserver `StudioDomainBridgeCard.svelte` s'il reste référencé dans `parity_contract_tests.rs`, ou ne pas le supprimer).
   - Ajouter les **12 nouveaux fichiers** dans `expected_paths` de `src/ui_bridge/parity_contract_tests.rs`.

---

## 7. Portes de Validation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X4-REPORT.md` :

1. **Intégrité des 11 fichiers protégés, tailles exactes & hygiène CSS :**
   - Vérifier `0` modification sur les 11 fichiers protégés (dont `src/editing_studio/text_audio.rs`, `src/storage.rs`, `studio.svelte.ts`, `StudioTimelineStrip.svelte`).
   - Vérifier tous les plafonds de taille de la Section 0, `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2.
2. **Svelte Check strict :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   *(BLOQUANT : `0 errors and 0 warnings`.)*
3. **Build UI v2 multi-chunks :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
4. **Cargo Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings
   ```
5. **Suites de tests ciblées hors-ligne (`-- --test-threads=1`, toutes `0 failed`) :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop sfx_pack -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop auto_captions -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop copyright_audit -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop transcript_edit -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop catalog -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_leases -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands -- --test-threads=1
   ```
6. **Porte Qualité Unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests
   ```
   *(BLOQUANT : `PASS`, `FAIL: 0`, `WARN: 0`.)*
7. **Build `debug` + Smoke Tests CLI réels & Rapport :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio catalog search --domain audio_sfx
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio captions probe
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio copyright audit
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio transcript list
   ```
   Consigner toutes les tailles en octets, les sorties exactes des 7 portes et le contrôle des 11 fichiers protégés dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X4-REPORT.md`.
