# LOT-MC1-SPEC — Cœur Motion Craft 30 fps, Design Tokens par Niche, Priorité Faceless & SRT 16:9

- **Date :** 2026-12-22
- **Base Git :** `5354b89a` (`main`)
- **Mode d'exécution :** Implémentation complète des Étapes 1 à 5 (Code-Only), puis **1 seule passe finale** de validation (`Invoke-MaintenanceGate.ps1` 6/6 PASS + build debug + `sync-agent-standard` + mise à jour des données BenchLab + commit git propre).

---

## 0. Fichiers protégés & Garde-fous stricts

**NE JAMAIS MODIFIER :**
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage/mod.rs`
- `native/track-content-desktop/browser-runtime/**`
- `scripts/bridge-watch.ps1`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `project/00000020/**` et `native/track-content-desktop/docs/niche-bootstrap/EP01-BENCHLAB-*.md`

**Contraintes de propreté :**
- 0 `#[allow(dead_code)]`, 0 `std::process::Command::new` brut (utiliser `crate::system_command::background_command`).
- 0 fichier Rust > 200 Ko, 0 fichier UI v2 > 45 Ko. Créer `src/ui_bridge/studio_motion_craft.rs` (ne pas grossir `studio_motion_ops.rs` déjà à 120 Ko).
- Attention à l'index Git : avant de commiter MC1, vérifier `git status --short` et **ne commiter QUE les fichiers de MC1** (ne pas embarquer les fichiers EP01 ou `maintenance-gate-report.md` déjà présents dans le worktree/index).

---

## 1. Marqueur `is_faceless` & Priorité Faceless dans `creators_radar`

### 1.1 Modèle & Persistance (`src/creators_radar/mod.rs`, `store.rs`)
- Ajouter `#[serde(default)] pub is_faceless: bool` sur `CreatorRecord`.
- Dans `CreatorsRadarStore::init_schema`, ajouter la migration idempotente :
  `ALTER TABLE radar_creators ADD COLUMN is_faceless INTEGER NOT NULL DEFAULT 0`
  (en vérifiant l'existence de la colonne comme pour les autres colonnes optionnelles, 0 octet dans `src/storage/mod.rs`).
- Lire et écrire `is_faceless` dans `add_creator` / `update_creator` / `list_creators` / `creator_from_row`.
- Mettre à jour `schemas/creators-creator-request.v1.schema.json` pour accepter `"isFaceless": { "type": "boolean" }` (et alias `"is_faceless"` côté Rust).
- Ajouter une sous-commande CLI légère dans `src/agent_cli/creators.rs` (ou flag sur l'update créateur existant) :
  - `creators set-faceless <creator-id> [--faceless <true|false>]` (par défaut `true`) + RPC `creators.set_faceless` dans `src/ui_bridge/creators_radar.rs` + entrée SSOT dans `catalog_cli_creators.rs`.

### 1.2 Sélection Top 3 Faceless (`src/creators_radar/reference_pack.rs`)
- Étendre `select_niche_reference_pack` (ou ajouter `select_niche_reference_pack_with_options(..., prefer_faceless: bool)`) :
  - Par défaut, lire `prefer_faceless_references` depuis `NicheForgeStore` pour la niche active (ou accepter le flag CLI `--prefer-faceless` / `--all-formats` sur `creators references top3`).
  - Dans `score_video(...)`, si `prefer_faceless && creator.is_some_and(|c| c.is_faceless)`, ajouter un bonus décisif **`+35.0`** (et ajouter `is_faceless: bool` sur `NicheReferenceVideo`).
  - Lors de la sélection finale des `target_count` vidéos, si `prefer_faceless` est actif et qu'au moins 1 vidéo éligible provient d'un créateur `is_faceless == true`, garantir qu'au moins `min(target_count, 2)` emplacements (voire `target_count` si assez de créateurs faceless distincts existent) proviennent de créateurs `is_faceless == true` avant de compléter avec les autres créateurs.

---

## 2. `DesignTokens` Exécutables dans `NicheStyleProfile::visual_grammar`

### 2.1 Struct & Validation (`src/niche_forge/store_skills.rs`, `schemas/niche-forge-style-request.v1.schema.json`)
- Dans `src/niche_forge/store_skills.rs`, définir `DesignTokens` (`#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]`, `#[serde(default, rename_all = "camelCase", deny_unknown_fields)]`) avec valeurs par défaut sobres (niveau ByteByteGo / CodeHead, 0 néon IA) :
  - `canvas_bg_hex: String` (`"#111318"`)
  - `surface_bg_hex: String` (`"#1A1D24"`)
  - `border_subtle_hex: String` (`"#2A2F3A"`)
  - `text_primary_hex: String` (`"#F8FAFC"`)
  - `text_muted_hex: String` (`"#94A3B8"`)
  - `accent_primary_hex: String` (`"#3B82F6"`)
  - `accent_secondary_hex: String` (`"#22C55E"`)
  - `accent_danger_hex: String` (`"#EF4444"`)
  - `allow_neon_glow: bool` (`false`)
  - `max_nested_boxes: u8` (`1`, borné `0..=2`)
  - `whitespace_min_pct: u8` (`50`, borné `20..=80`)
  - `bottom_safe_zone_px: u16` (`110`, borné `0..=240`)
  - `caption_mode_16x9: String` (`"srt_sidecar"`, enum `"srt_sidecar" | "burned_kinetic"`)
  - `caption_mode_9x16: String` (`"burned_kinetic"`, enum `"burned_kinetic" | "srt_sidecar"`)
  - `visual_grammar_preset: String` (`"bytebytego_codehead"`, enum `"bytebytego_codehead" | "editorial_doc" | "custom"`)
  - `prefer_faceless_references: bool` (`true`)
- Ajouter `#[serde(default)] pub design_tokens: DesignTokens` dans `VisualGrammar` (0 migration SQLite : sérialisé dans `visual_grammar_json`).
- Valider les champs hex (`#RRGGBB`), enums et bornes dans `normalize_visual_grammar` ; mettre à jour `schemas/niche-forge-style-request.v1.schema.json` sous `visualGrammar.properties.designTokens`.

---

## 3. Moteur Natif Motion Craft 30 fps & 5 Composants Paramétriques Pro

### 3.1 Module Rust `native/track-content-desktop/src/editing_studio/motion_craft.rs` (< 28 Ko)
Déclarer `pub mod motion_craft;` dans `src/editing_studio/mod.rs`.

1. **Catalogue des 5 composants paramétriques (`MotionCraftComponentId`) :**
   - `kinetic_stat_hero` : compteur roulant `0 -> targetValue` (préfixe/suffixe, unité, date source, jusqu'à 4 pastilles de marques/logos SVG ou noms).
   - `proportional_bar_duel` : 2 à 5 barres horizontales proportionnelles qui poussent en direct au moment exact `revealAtSec` de chaque barre (nom, valeur numérique, libellé affiché, couleur, note discrète, étiquette source).
   - `workflow_pipeline_flow` : schéma façon **ByteByteGo** : 2 à 6 nœuds reliés par des flèches SVG `stroke-dashoffset` (*Trim Path*) qui se tracent 1 par 1 aux `stepTimesSec`, avec impulsion lumineuse traversant chaque nœud et 1 à 3 compteurs comparatifs en bas qui s'incrémentent en direct selon `mode: "fixed_one" | "per_step"`, plus un bandeau conclusion optionnel strictement au-dessus de `bottomSafeZonePx`.
   - `ui_zoom_spotlight` : met en scène 1 à 3 vraies captures d'interface (`imagePath` local) sur fond mat avec coins arrondis et ombre douce, caméra virtuelle qui zoome proprement vers `targetRectPx: { x, y, w, h }` (au pixel près dans l'image source) avec surligneur animé + curseur subtil + cartel source daté.
   - `clean_typo_punch` : respiration typographique plein écran façon **Fireship / CodeHead** sur fond mat nu (0 boîte, 1 à 3 lignes courtes, 1 mot/expression accentué en couleur vive ou souligné).

2. **Fusion automatique des `DesignTokens` & Génération `NativeHtmlMotionScene` :**
   - `build_motion_craft_scene(req: &MotionCraftRenderRequest, tokens: &DesignTokens) -> Result<BuiltMotionCraftScene, String>` :
     - Valide `duration_sec` (`0.8..=20.0`), `fps` (`24 | 30 | 60`, défaut `30`), `width`/`height` (défaut `1920x1080` pour `16:9` ou `1080x1920` pour `9:16`), paramètres spécifiques au composant, et les chemins d'images locales éventuels (anti-path-traversal).
     - Produit un HTML complet autonome s'appuyant sur `gsap-3.14.2` local et `window.__tcSeek(timeSec)` (compatible `native-scene-bridge.js`) respectant strictement `tokens` (`canvasBgHex`, `allowNeonGlow == false` -> zéro gradient néon violet/bleu, `maxNestedBoxes <= 1`, `bottomSafeZonePx` réservé).
     - Calcule une clé de cache SHA-256 déterministe (`cache_key`) incluant le composant, les paramètres normalisés, les `DesignTokens`, le hash des images d'entrée et la version du générateur.
     - Calcule automatiquement la liste déterministe **`sfx_cues: Vec<MotionCraftSfxCue>`** (`offset_ms`, `sfx_id`, `gain`, `reason`) calée sur chaque battement d'animation (ex. `sfx:hit_editorial` à `0 ms`, `sfx:pop_badge` à chaque `revealAtSec` de barre, `sfx:click_ui` à chaque nœud du workflow, `sfx:camera_shutter` sur chaque capture UI).

3. **Rendu 30 fps & Audit Pré-Rendu (`tools/studio-motion-craft-render.mjs`, < 18 Ko) :**
   - Script Node permanent versionné (zéro script jetable dans `%TEMP%`) invoqué par `motion_craft::render_motion_craft_clip(...)` via `crate::system_command::background_command("node")` :
     - Reçoit un JSON temporaire `{ htmlPath, outputMp4Path, width, height, fps, durationSec, bottomSafeZonePx, auditTimesSec, ffmpegPath, browserPath }`.
     - Lance Edge/Chrome headless (protocole CDP sur port éphémère, avec nettoyage strict du processus en `finally`) sur `htmlPath`.
     - **Passe 1 — `DomPreRenderAudit` bloquant :** avance `window.__tcSeek(t)` sur 4 instants clés (`0.25`, `50%`, `75%`, `95%`), mesure les `getBoundingClientRect()` des textes/cartes `[data-mc-box]` et renvoie le JSON d'audit à Rust (ou vérifie directement : 0 élément hors-cadre, 0 collision entre boîtes texte sœurs, 0 intrusion dans `height - bottomSafeZonePx`). En cas d'échec, échoue proprement avec le détail exact des collisions sans encoder un MP4 défectueux.
     - **Passe 2 — Encodage MP4 30 fps :** capture les frames exactes `0..totalFrames` en avançant `window.__tcSeek(frame / fps)` et les pipe vers `ffmpeg.exe` embarqué (`libopenh264` avec repli automatique `h264_mf` / `libx264`, `yuv420p`, `-b:v 6M`, `+faststart`).
   - Cache intelligent : si le MP4 correspondant à `cache_key` existe déjà dans `medias/<folderId>/01_sources/motion_craft/<component>_<shortHash>.mp4` et que `force_rerender` est `false`, le réutilise immédiatement (`cacheHit: true`, ~0 ms).
   - Option `insertOnTimeline: bool` (avec `projectId`, `compositionId`, `startUs`, `trackId?`, `autoPlaceSfx?`) : si activée, importe le MP4 comme `VideoClip` sur la timeline (notifie `studio.composition.updated`), enregistre les métadonnées `motionCraft` dans la composition/asset pour permettre la réédition ultérieure, et si `autoPlaceSfx == true`, pose automatiquement les `sfxCues` calculés via `sfx_pack` à `startUs + offset_ms * 1000`.

### 3.2 Parité 1:1 CLI ↔ RPC ↔ Schéma ↔ SSOT ↔ Guard
- **Schéma :** `native/track-content-desktop/schemas/studio-motion-craft-request.v1.schema.json`, enregistré dans `src/agent_cli/schemas.rs`.
- **CLI (`src/agent_cli/editing_studio/motion_studio.rs` & `src/agent_cli/mod.rs`) :**
  - `editing-studio motion craft-catalog`
  - `editing-studio motion craft-render <request.json> [--dry-run]` (`--dry-run` retourne la scène validée, `cacheKey`, `sfxCues`, durée et HTML sans lancer de rendu).
- **RPC (`src/ui_bridge/studio_motion_craft.rs`, routé dans `studio_dispatch.rs`) :**
  - `studio.motion.craft.catalog` (ajouté à `READ_METHODS` dans `src/workspace_leases/guard.rs`)
  - `studio.motion.craft.render`
- **SSOT (`src/agent_registry/catalog_cli_studio.rs`) :**
  - `cli.editing_studio.motion.craft_catalog`
  - `cli.editing_studio.motion.craft_render`
- **Parity Contract (`src/ui_bridge/parity_contract_tests.rs`) :** ajouter `src/editing_studio/motion_craft.rs`, `src/ui_bridge/studio_motion_craft.rs`, `schemas/studio-motion-craft-request.v1.schema.json`.

---

## 4. Export SRT Sidecar, `word_timings.json` & Tolérance 16:9 Clean-Screen

### 4.1 `src/editing_studio/auto_captions.rs`
- Ajouter `pub fn format_srt(segments: &[CaptionSegment]) -> String` (format SRT strict `HH:MM:SS,mmm --> HH:MM:SS,mmm`, index 1..N, UTF-8).
- Ajouter `pub fn export_composition_srt(project_id: &str, composition_id: Option<&str>, output_path: Option<&Path>) -> Result<Value, String>` :
  - Extrait les segments depuis les clips de `"Légendes Auto"` (ou, à défaut, depuis `comp.text_audio.passages`), écrit le fichier `.srt` (par défaut `medias/<folderId>/04_rendus/<composition_id>_subtitles.srt`) ET le compagnon `word_timings.json` (segments + estimation/horodatage des mots), et retourne `{ ok, srtPath, wordTimingsPath, segmentCount }`.
- Dans `generate_auto_captions(...)`, ajouter le paramètre optionnel `sidecar_only: bool` (défaut `false`) :
  - Quand `sidecar_only == true` (mode 16:9 propre façon ByteByteGo/CodeHead), enregistre les passages temporels dans `comp.text_audio.passages`, exporte immédiatement `.srt` + `word_timings.json`, **sans** poser de `TextClip` brûlés permanents en bas de l'image.
- Exposer CLI (`src/agent_cli/editing_studio/audio_captions.rs`) :
  - `editing-studio captions export-srt [--project ID] [--composition ID] [--output PATH]`
  - Flag `--sidecar-only` sur `editing-studio captions generate`.
- Exposer RPC `studio.captions.export_srt` dans `src/ui_bridge/studio_x4_ops.rs` et enregistrer `cli.editing_studio.captions.export_srt` dans `src/agent_registry/catalog_cli_studio_ext.rs`.

### 4.2 Tolérance 16:9 Clean-Screen dans `src/editing_studio/retention_audit.rs`
- Dans `audit_composition_retention_with_config`, pour le calcul de `captions_score` :
  - Déterminer `is_landscape_16x9 = comp.width >= comp.height`.
  - Si `comp.text_clips.is_empty()` ET `is_landscape_16x9` ET `!comp.text_audio.passages.is_empty()` (synchronisation Whisper / SRT sidecar présente sans sous-titres brûlés) :
    - Ne **pas** émettre `MISSING_CAPTIONS` et attribuer `captions_score = 92` (standard YouTube 16:9 natif ByteByteGo / Fireship / CodeHead).
  - En format vertical `9:16` (`comp.height > comp.width`), conserver l'exigence de légendes brûlées visibles (`MISSING_CAPTIONS` si `text_clips.is_empty()`).

---

## 5. Skills Globaux, Tests Unitaires, Données BenchLab & Validation Finale

### 5.1 Mise à jour Skill Global (`resources/editing-studio/visual-skills/visual_production_director.{md,json}`)
- Documenter la commande native **`editing-studio motion craft-catalog`** et **`editing-studio motion craft-render <request.json>`** comme **voie n°1 obligatoire** pour toutes les scènes data, compteurs, comparatifs, schémas de workflow et zooms UI (interdiction d'improviser des scripts HTML/CDP jetables quand un composant Motion Craft couvre le besoin).
- Documenter le mode **`captions generate --sidecar-only` / `captions export-srt`** pour le 16:9 long-form (zéro bandeau noir permanent collé sur les schémas, sous-titres natifs SRT YouTube + typo cinétique ciblée via `clean_typo_punch`).

### 5.2 Tests Unitaires Obligatoires (min. 5 nouveaux tests Rust)
1. `creators_radar::tests::reference_pack_prioritizes_faceless_creators_when_enabled` : vérifie qu'un créateur `is_faceless = true` avec un outlier plus faible remonte bien dans le Top 3 devant des créateurs face-caméra.
2. `niche_forge::tests::visual_grammar_design_tokens_roundtrip_and_validation` : vérifie valeurs par défaut anti-slop (`allow_neon_glow == false`, `caption_mode_16x9 == "srt_sidecar"`), sérialisation JSON rétrocompatible et rejet d'un hex invalide.
3. `editing_studio::motion_craft::tests::all_five_components_build_deterministic_html_and_sfx_cues` : teste la génération des 5 composants (`kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`), présence de `__tcSeek`, respect de `canvasBgHex`, 0 néon quand `allowNeonGlow == false`, et `sfx_cues` non vides.
4. `editing_studio::auto_captions::tests::format_srt_produces_valid_timestamps_and_indices` : vérifie le format exact SRT `00:00:00,000 --> 00:00:01,500`.
5. `editing_studio::retention_audit::tests::landscape_16x9_with_passages_does_not_penalize_missing_burned_captions` : vérifie que 16:9 + passages synchronisés donne `captions_score == 92` (0 `MISSING_CAPTIONS`), alors que 9:16 sans `text_clips` continue d'émettre `MISSING_CAPTIONS`.

### 5.3 Passe Unique de Validation, Configuration BenchLab & Commit Propre
1. Vérifier que `track-content-desktop.exe` est fermé.
2. Exécuter `Invoke-MaintenanceGate.ps1` (8 cœurs) : **6/6 PASS**, `FAIL: 0`, `WARN: 0`, 0 warning Clippy, 0 erreur `svelte-check`, tous tests Rust verts.
3. Recompiler le binaire debug `track-content-desktop` et lancer `editing-studio skills sync-agent-standard`.
4. **Configuration BenchLab (`ch_c79df4bc63454c628e44a7ad84c3f297`) via le nouveau binaire :**
   - Marquer les 3 chaînes faceless (`ByteByteGo`, `Fireship`, `CodeHead`) avec `creators set-faceless <creatorId> --faceless true`.
   - Vérifier `creators references top3 --channel-id ch_c79df4bc63454c628e44a7ad84c3f297 --count 3 --window-days 180 --prefer-faceless` et confirmer dans le rapport que les 3 chaînes faceless remontent enfin !
   - Mettre à jour le profil de style BenchLab (`niche-forge style get` -> ajouter `visualGrammar.designTokens` propre mat ByteByteGo/CodeHead `#111318`, `allowNeonGlow: false`, `maxNestedBoxes: 1`, `captionMode16x9: "srt_sidecar"`, `preferFacelessReferences: true` -> `niche-forge style save`).
   - Smoke test lecture seule : `editing-studio motion craft-catalog` + 1 appel `editing-studio motion craft-render <tmp.json> --dry-run` sur `workflow_pipeline_flow`.
5. Rédiger `native/track-content-desktop/docs/motion-craft-evolution/LOT-MC1-REPORT.md` avec toutes les preuves.
6. Faire un commit git propre incluant **uniquement** les fichiers de `MC1` (ne pas embarquer `project/00000020/`, `EP01-BENCHLAB-*.md`, `.agents/skills/tc-*`, ni `maintenance-gate-report.md`).
