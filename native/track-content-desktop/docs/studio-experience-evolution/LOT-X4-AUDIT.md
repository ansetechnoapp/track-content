# LOT-X4-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-X4

Date : 2026-12-17  
Périmètre audité : **100 % des 12 nouveaux fichiers et fichiers modifiés du Lot X4** (`LOT-X4-REPORT.md`, `sfx_pack.rs`, `auto_captions.rs`, `copyright_audit.rs`, `transcript_edit.rs`, `studio_x4_ops.rs`, `audio_captions.rs`, 3 schémas JSON v1, `studioX4.svelte.ts`, `StudioAudioCatalogPanel.svelte`, `StudioCaptionsPanel.svelte`, `StudioMontageView.svelte`, `workspace_leases/guard.rs`, `catalog_cli_studio_ext.rs`, `schemas.rs`, `parity_contract_tests.rs`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 bugs critiques de données/timeline + 2 défauts hauts d'audit/UX) avant validation définitive du Lot X4 et passage au Lot X5.**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **11 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Portes qualité, sécurité subprocess & parité :** `pnpm check` (`0 errors, 0 warnings`), `pnpm build` (`93` assets), `cargo clippy --bins --tests -- -D warnings` (`0 warning`, `0 #[allow(dead_code)]`), `no_unprotected_commands` (`7/7 PASS`), `agent_registry` (`25/25`), `schemas` (`25/25`), `parity_contract_tests` (`3/3`), `workspace_leases/guard.rs` (4 `READ_METHODS` X4), `Invoke-MaintenanceGate.ps1` (`PASS`, `FAIL: 0, WARN: 0`).
- **T14 `src/editing_studio/sfx_pack.rs` (`11 721 o`) :** synthèse WAV PCM 16-bit 48 kHz déterministe propre sur 14 SFX CC0, piste dédiée `"SFX"`.

---

## Correctif 1 (CRITIQUE — `TextPassage.end_us` corrompu à `0` + non décalé en Ripple + styles `MinimalBottom`/`PillAccent` mal placés) — `auto_captions.rs` & `transcript_edit.rs`

### Défauts constatés dans le code
1. Dans `src/editing_studio/auto_captions.rs:249` : `TextPassage` possède les champs `start_us` et **`end_us`** (`#[serde(default)]` = `0`), et **aucun champ `duration_us`**. Passer `"duration_us": dur` dans `serde_json::from_value` est ignoré silencieusement par Serde : **chaque passage créé a `end_us == 0`**.
2. Dans `src/editing_studio/transcript_edit.rs:212` : la boucle Ripple décale `p.start_us -= cut_dur` mais **ne décale jamais `p.end_us`** (laissant des intervalles incohérents).
3. Dans `src/editing_studio/auto_captions.rs:236–247` & `289–302` :
   - `CaptionStylePreset::MinimalBottom` mappe vers `TextPresetKind::Default` qui retourne `treatment = None`, `y_percent = 50.0` (plein milieu de l'écran) et `font_size_px = 72.0` : les sous-titres `MinimalBottom` ne sont ni en bas, ni typés `TextRole::Subtitle`, et appliquer `MinimalBottom` en lot laisse l'ancien `TextTreatment` (fond/pilule précédent) collé sur les clips !
   - `PillAccent` et `KineticYellow` conservent les positions `y_percent` de titre (`20.0` en haut / `50.0` au centre) au lieu du bas d'écran (`84.0`).

### Correction exacte
1. **`auto_captions.rs` (`< 24 000 o`) :**
   - Dans `insert_caption_segments_into_composition` : remplacer `"duration_us": dur` par **`"end_us": start + dur`** lors de la création de `TextPassage`.
   - Créer un helper `build_caption_clip_and_treatment(clip_id, track_id, start, dur, style)` qui :
     - positionne toujours les légendes en bas d'écran (`clip.y_percent = 84.0`),
     - pour `MinimalBottom`, construit explicitement `TextClip` (`font_size_px = 46.0`, `color_hex = "#FFFFFF"`, `y_percent = 84.0`) + `TextTreatment::neutral_for_clip(clip_id)` avec `role = TextRole::Subtitle`, `font_weight = 600`, `max_width_percent = 90.0`, et ombre douce (remplaçant proprement tout ancien `TextTreatment` dans `apply_caption_style_batch`),
     - met aussi à jour `clip.y_percent` et `clip.bold` dans `apply_caption_style_batch`.
   - Dans le test `insert_and_batch_style_captions_updates_treatments` : vérifier `comp.text_audio.passages[0].end_us == 1_500_000`, `y_percent == 84.0`, et vérifier qu'un passage en lot vers `MinimalBottom` remplace bien le `TextTreatment` (zéro background résiduel, `role == TextRole::Subtitle`).
2. **`transcript_edit.rs` (`< 18 000 o`) :**
   - Dans la boucle Ripple sur `comp.text_audio.passages` :
     ```rust
     if p.start_us >= cut_end {
         p.start_us -= cut_dur;
         p.end_us = (p.end_us - cut_dur).max(p.start_us);
     }
     ```
   - Corriger la fixture de test `update_transcript_syncs_clip_and_passage` pour utiliser `"end_us": 1000000` (au lieu de `"duration_us"`).

---

## Correctif 2 (CRITIQUE — `transcript_edit.rs` : les `image_clips` et `text_clips` qui chevauchent la coupe Ripple perdent toute leur moitié droite)

### Défaut constaté dans le code
Dans `src/editing_studio/transcript_edit.rs:193–209`, les boucles sur `comp.image_clips` et `comp.text_clips` omettent le cas `s < cut_start && e > cut_end` et tombent dans `else if s < cut_start { c.duration_us = cut_start - s; }`. Exciser une hésitation de `1 s` au milieu d'une image B-roll de `15 s` ou d'un titre persistant **supprime définitivement toute la suite du clip après `cut_end`**.

### Correction exacte
Dans `src/editing_studio/transcript_edit.rs` :
- Dans les deux boucles `comp.image_clips` et `comp.text_clips`, ajouter avant `else if s < cut_start` :
  ```rust
  else if s < cut_start && e > cut_end {
      c.duration_us = (c.duration_us - cut_dur).max(1);
      shifted_count += 1;
      next.push(c);
  }
  ```
- Enrichir le test `delete_ripple_splits_overlapping_audio_and_shifts_downstream` (ou ajouter un 4e test) avec un `ImageClip` (`0..5_000_000`) chevauchant la coupe (`2..3 s`) + un `TextPassage` aval (`4..5 s`) et vérifier : `image_clip.duration_us == 4_000_000`, `passage.start_us == 3_000_000`, `passage.end_us == 4_000_000`.

---

## Correctif 3 (CRITIQUE — `auto_captions.rs` : sélection prioritaire `Voiceover`, nettoyage `tmp_dir` garanti & découpage UTF-8 en caractères)

### Défauts constatés dans le code
1. Ligne 321 : `comp.audio_clips.first()` ne filtre pas `AudioClipKind::Voiceover` : si un SFX ou une musique précède la voix off, Whisper transcrit le bruitage.
2. Ligne 367 : si `run_scheduled_media_command("ffmpeg", ...)` renvoie `Err(...)`, `tmp_dir` reste orphelin sur disque ; de plus l'existence de `source_path` sur disque n'est pas vérifiée avant FFmpeg.
3. Ligne 163 : `cur_len + 1 + w.len()` compte les **octets UTF-8** au lieu de `w.chars().count()` (pénalise les mots français accentués).

### Correction exacte
Dans `src/editing_studio/auto_captions.rs` :
1. Prioriser explicitement `comp.audio_clips.iter().find(|c| c.kind == AudioClipKind::Voiceover)` avant `comp.audio_clips.first()` puis `comp.video_clips.first()`.
2. Vérifier `if !std::path::Path::new(&source_path).is_file() { return Err(...); }` avant de créer `tmp_dir`, et utiliser un petit garde RAII `struct TempDirCleanup(PathBuf)` (avec `impl Drop`) pour garantir la suppression de `tmp_dir` sur **tous** les chemins de sortie (succès comme erreur FFmpeg/Whisper).
3. Utiliser `w.chars().count()` dans `parse_whisper_json_segments`.

---

## Correctif 4 (HAUT — `copyright_audit.rs` : faux positif `"missing"` dans un nom de fichier + détection IA manquante sur `video_clips`)

### Défauts constatés dans le code
1. Ligne 43 : `asset_path.contains("missing")` déclenche un **blocker `MISSING_AUDIO_SOURCE`** sur un fichier parfaitement valide nommé par exemple `the_missing_link_cc0.mp3`.
2. Lignes 124–129 : les marqueurs IA (`google_flow`, `flow_`, `imagen`, `ai_gen`) ne sont vérifiés que sur `image_clips`, pas sur `video_clips` (ex. B-roll vidéo générés par Google Flow / Veo).

### Correction exacte
Dans `src/editing_studio/copyright_audit.rs` (`< 18 000 o`) :
1. Résoudre `let asset = comp.assets.iter().find(|a| a.asset_id == clip.asset_id);` et ne lever `MISSING_AUDIO_SOURCE` que si `asset.is_none()` ou `asset.is_some_and(|a| a.path.trim().is_empty())` (ne plus tester `.contains("missing")`). Vérifier les marqueurs CC0/provenance sur `format!("{} {}", a.path, a.name).to_lowercase()`.
2. Dans la boucle `for v in &comp.video_clips`, vérifier aussi si le chemin/nom de l'asset vidéo contient `google_flow`, `flow_`, `imagen`, `veo_`, ou `ai_gen` pour activer `synthetic_disclosure_recommended = true`.
3. Ajouter un 4e test unitaire vérifiant qu'un fichier nommé `missing_link_cc0.mp3` ne bloque pas, que `STATIC_SLIDESHOW_RISK` se déclenche au-delà de 60 % d'images fixes, et qu'un clip vidéo `veo_clip.mp4` active `synthetic_disclosure_recommended`.

---

## Correctif 5 (HAUT — UI v2 : icône `"shield"` inexistante, aperçu individuel des 14 SFX, refresh stale & écriture inutile sur `onblur`)

1. **`StudioCatalogBrowser.svelte` (`< 18 000 o`) :**
   - Ajouter la prop optionnelle `onPreviewItem?: (item: StudioCatalogItem) => void`.
   - Quand `onPreviewItem` est fournie, afficher un micro-bouton aperçu `<button type="button" class="cb-preview-btn" aria-label="Écouter aperçu" onclick={() => onPreviewItem(item)}><Icon name="play" size={10} /></button>` sur chaque carte (positionné en bas à droite de `.cb-thumb`, 100 % `tokens.css`).
2. **`StudioAudioCatalogPanel.svelte` (`< 11 000 o`) :**
   - Remplacer `<Icon name="shield" size={13} />` (absent de `Icon.svelte`) par `<Icon name={studioX4.copyrightReport?.blockerCount ? 'alertTriangle' : 'check'} size={13} />`.
   - Passer `onPreviewItem={(item) => { lastPreviewSlug = item.id.replace(/^sfx:/, ''); void studioX4.previewSfx(lastPreviewSlug); }}` à `<StudioCatalogBrowser>` afin que les **14 SFX** soient tous pré-écoutables individuellement en 1 clic (le bouton supérieur `Aperçu SFX` réécoute `lastPreviewSlug`).
   - Sur le bouton `Audit Droits`, après exécution de `studioX4.runCopyrightAudit()`, afficher une pastille de verdict compacte (ou permettre de basculer vers `studio.setLeftTab('Légendes')` pour consulter la liste détaillée).
3. **`StudioCaptionsPanel.svelte` (`< 16 000 o`) :**
   - Sonder Whisper une seule fois (`if (!studioX4.whisperProbe) void studioX4.probeWhisper();`).
   - Suivre explicitement `const _compKey = \`${studio.activeComp?.composition_id ?? ''}:${studio.activeComp?.revision ?? 0}\`;` dans le `$effect` pour rafraîchir automatiquement `Transcription` / `Droits YouTube` lors d'un changement de composition ou d'une édition timeline.
   - Sur `onblur` et `Enter` de `.cp-seg-input`, n'appeler `studioX4.updateTranscriptText(seg.clipId, val)` **que si `val !== seg.text`** (évite les mutations RPC et incréments de révision SQLite fantômes).

---

## Portes de Revalidation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter **`## 4. Revalidation post-audit X4`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X4-REPORT.md` :

1. Vérifier les **11 fichiers protégés** (`0` modification), les plafonds de taille de `LOT-X4-SPEC.md`, `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2, `0` occurrence de `"shield"` dans `StudioAudioCatalogPanel.svelte`.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0**.
5. Les 10 suites ciblées (`-- --test-threads=1`, toutes `0 failed`) : `sfx_pack`, `auto_captions`, `copyright_audit`, `transcript_edit`, `catalog`, `workspace_leases`, `agent_registry`, `schemas`, `parity_contract_tests`, `--test no_unprotected_commands`.
6. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` → **`PASS` (`FAIL: 0, WARN: 0`)**.
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` + les 4 smoke tests CLI (`audio_sfx`, `captions probe`, `copyright audit`, `transcript list`).
