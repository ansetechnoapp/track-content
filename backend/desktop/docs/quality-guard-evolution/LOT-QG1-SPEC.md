# LOT-QG1-SPEC — Verrous Anti-Contournement & Anti-Skip (`active_planner`), Top 3 Références Récentes par Niche (`creators_radar`) & Comparaison YouTube Sans Téléchargement

Date : 2026-12-15  
Plan directeur : `native/track-content-desktop/docs/quality-guard-evolution/MASTER-PLAN.md`  
Rapport obligatoire en fin de tâche : `native/track-content-desktop/docs/quality-guard-evolution/LOT-QG1-REPORT.md`

---

## 0. Fichiers Protégés, Budgets & Garde-fous Absolus

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `scripts/bridge-watch.ps1`

### 0.2 Plafonds de Modularité & Hygiène
- Créer des sous-modules dédiés :
  - `src/creators_radar/reference_pack.rs` (`<= 14 Ko`) : sélection déterministe Top 3+ vidéos récentes par niche.
  - `resources/ui-v2/src/components/studio/ReferenceYoutubeEmbed.svelte` (`<= 7 Ko`) : lecteur `youtube-nocookie.com` piloté par `postMessage` (play/pause/mute/seek) afin que `ReferenceSlotCard.svelte` reste `< 22 Ko`.
- **0 fichier Rust `> 204 800` o**, **0 fichier UI v2 `> 46 080` o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** (`no_unprotected_commands` 7/7 PASS), **0 `<form>` sous `components/planner/`**, **0 nouvelle couleur hex** dans UI v2 (100 % `tokens.css`).
- **`svelte-check` à `0 errors and 0 warnings`**, **`cargo clippy --bins --tests -- -D warnings` à `0 warning`**.

---

## 1. Étape 1 — Verrous Anti-Contournement & Anti-Skip (`active_planner` + `niche_forge`)

### 1.1 Durcissement réel de `max_static_span_sec` (`src/active_planner/verifier/composition.rs`)
Corriger les 2 failles exploitées lors du montage d'EP01 ASML :
1. **Ignorer les pistes masquées (`track.visible == false`) :**
   - Construire `visible_track_ids: HashSet<&str>` depuis `composition.tracks` (`t.visible == true`).
   - Ne collecter aucun clip (`video`, `image`, `text`, `graphic`, `quiz`) appartenant à une piste masquée (`!visible_track_ids.contains(track_id)`). Ainsi, les sous-titres de la piste `Script` masquée ne génèrent plus de faux points de rupture visuelle.
2. **Fusionner les faux `split` d'une même image fixe (`merge_static_image_splits`) :**
   - Deux `ImageClip` contigus (écart `<= 50_000 µs`) sur la même piste visible qui référencent **le même `asset_id`** ne comptent **plus** comme une rupture visuelle **sauf si** :
     - l'un des deux clips possède au moins 1 `keyframe` dans `composition.keyframes`, OU
     - l'un des deux clips est ciblé par une `StageAction` dans `composition.stage_actions`, OU
     - leurs réglages de variation/transformation (`clip_transforms`, `clip_visual_variations`, `clip_effects`) diffèrent réellement.
   - Sinon, leurs intervalles `(start_us, end_us)` sont fusionnés en un seul segment statique continu avant calcul de `max_static_span_sec` !
   - *Conséquence directe :* couper une image fixe de 6 s en 2 morceaux de 3 s via `split` mesure toujours **`6.0 s`** et **échoue** au contrôle `<= 4.0 s` tant que l'agent n'ajoute pas un vrai changement d'image, un zoom/mouvement en keyframe ou une `StageAction`.

### 1.2 5 Nouveaux `auto_checks` Rust Infalsifiables (`niche_forge/mod.rs` + `active_planner/verifier.rs`)
Étendre `AUTO_CHECK_KINDS` (de 12 à **17** entrées, en mettant à jour les tests de validation et `schemas/niche-forge-skill-request.v1.schema.json` si l'enum y est listée) :
1. **`min_distinct_visual_assets`** (`gte`, entier `>= 1`) :
   - Compte le nombre d'`asset_id` visuels **distincts** réellement utilisés par des `image_clips` / `video_clips` actifs (non désactivés, sur piste visible) dans la `Composition` SQLite.
2. **`min_motion_animations`** (`gte`, entier `>= 1`) :
   - Compte `distinct_animated_clips` dans la `Composition` SQLite : nombre de clips visuels/texte/graphiques actifs possédant au moins 1 `keyframe` (avec `>= 2` valeurs distinctes pour la même propriété), OU 1 `stage_action`, OU 1 `slow_zoom` / `vector_rig` animé. Interdit un montage 100 % diaporama statique.
3. **`min_audio_layers`** (`gte`, entier `>= 1`) :
   - Compte le nombre de pistes audio **distinctes et non mutées** (`!track.muted`) contenant au moins 1 `audio_clip` actif (ex. `>= 2` = Voix + Musique/SFX).
4. **`preview_contact_sheet_clean`** (`exists` ou `true`) :
   - Vérifie directement en appelant `capture_composition_preview_from_store` (ou en validant le rapport de capture le plus récent sur la `revision` courante) que :
     - la composition possède `missing_asset_count == 0`,
     - `visible_script_text_overlay_frames == 0` (aucun texte de la piste `Script` superposé par erreur),
     - chaque frame échantillonnée (6 points) a au moins 1 clip visuel actif (`active_visual_clip_ids.len() >= 1`).
   - *Note performance :* exécuter la vérification de présence/métadonnées + pistes visibles directement en mémoire (sans ré-encoder un PNG complet si non demandé, via une fonction légère `audit_composition_visual_frames(&comp, 6)` dans `preview_capture.rs`, `< 5 ms` hors-ligne !).
5. **`min_recent_niche_references`** (`gte`, entier `>= 1`, valeur standard `3`) :
   - Interroge `select_niche_reference_pack` (Étape 2) pour la `channel_id` du plan et vérifie `selected.len() >= expected` (au moins 3 vidéos récentes valides dans la niche).

### 1.3 Verrous Anti-Skip & Ordre Strict (`src/active_planner/store_ops.rs`)
1. **Ordre strict sur `complete_step` :**
   - Vérifier que l'étape ciblée correspond bien à `plan.current_step_id` (et a `status == "active"` ou `"waiting_human"` avec décision résolue). Rejeter avec `step_out_of_order` toute tentative de clôturer une étape `pending` en sautant une étape antérieure.
2. **Verrouillage dur sur `skip_step` :**
   - Refuser (`mandatory_step_cannot_be_skipped`) de sauter toute étape qui possède `requires_human_gate == true` **OU** au moins un `auto_check` autre que `non_empty_artifact`, **sauf** si une décision humaine explicite (`linked_decision_id` au statut `"resolved"`) autorise le saut.
   - Enregistrer dans `active_plan_receipts` un reçu `outcome = "skipped"` contenant obligatoirement `reason` (`>= 10` caractères).
3. **Injection dans les nouveaux gabarits (`src/niche_forge/compiler.rs`) :**
   - Dans le compilateur par défaut du gabarit 18 étapes :
     - Étape `01 · idea_angle_selection` : inclure `min_recent_niche_references >= 3`,
     - Étape `13 · stage_25d_and_motion_pass` : inclure `min_motion_animations >= 6` et `has_world_applied == true`,
     - Étape `14 · sfx_and_music_polish` : inclure `min_audio_layers >= 2`,
     - Étape `15 · pacing_and_style_self_audit` : inclure `preview_contact_sheet_clean == true`, `max_static_span_sec <= style.pacing.max_static_span_sec`, `zero_clip_overlap == true`.

---

## 2. Étape 2 — Sélecteur Automatique « Top 3+ Vidéos Récentes par Niche » (`creators_radar`)

### 2.1 Nouveau Module `src/creators_radar/reference_pack.rs` (`<= 14 Ko`)
Déclarer `pub mod reference_pack;` dans `src/creators_radar/mod.rs` et ré-exporter `NicheReferenceVideo`, `NicheReferencePack`, `select_niche_reference_pack`.

#### Critères de sélection déterministes (stricts, transparents, reproductibles)
Paramètres : `channel_id: &str`, `min_count: usize` (défaut `3`, borné `1..=8`), `max_age_days: u32` (défaut `90`), `min_duration_sec: u32` (défaut `240`).
1. Charger les créateurs suivis de la niche (`creators_by_id`) et toutes les vidéos de la niche (`status != "dismissed"`, `is_short == false`, `duration_sec >= min_duration_sec`, `youtube_video_id` non vide).
2. **Fenêtre de récence progressive :**
   - Passe 1 : vidéos publiées dans les **`max_age_days` (90 j)** derniers jours.
   - Si `< min_count` vidéos éligibles : Passe 2 élargie à **`180 j`** (`window_relaxed = true`, `applied_window_days = 180`).
   - Si toujours `< min_count` : Passe 3 sur toutes les vidéos non-Shorts disponibles (`window_relaxed = true`, `applied_window_days = 0`, avertissement explicite dans `warnings`).
3. **Score de référence (0..100, pur & déterministe) :**
   - `performance_score` (50 %) : basé sur `outlier_ratio.max(discovery_ratio)` (plafonné à `5.0×`) + bonus logarithmique sur `view_count`,
   - `freshness_score` (30 %) : décroissance linéaire de `1.0` (0 jour) à `0.15` (`max_age_days`),
   - `velocity_and_study_bonus` (20 %) : bonus si le créateur a `freshness_status == "fresh"`, bonus `growth_velocity_score >= 1.5`, et bonus si la vidéo a déjà des patterns horodatés (`pattern_count > 0`) ou le statut `to_study`.
4. **Diversité Tri-Pôles obligatoire (Anti-clonage) :**
   - Sélectionner au maximum **1 vidéo par créateur** dans un premier temps.
   - Prioriser **1 vidéo de `local_leaders` (FR)** + **1 vidéo de `us_vanguard` (US)** + **1 vidéo de `rising_challengers` (En Croissance)** dès qu'une vidéo éligible existe dans chaque pôle.
   - Compléter jusqu'à `min_count` par meilleur score décroissant (sans doublon de `video_id`).
5. Retourner `NicheReferencePack` :
   - `channel_id`, `channel_name`, `target_count`, `applied_window_days`, `window_relaxed`, `ready` (`videos.len() >= target_count`), `warnings: Vec<String>`, `videos: Vec<NicheReferenceVideo>` (incluant `video_id`, `youtube_video_id`, `video_url`, `embed_url`, `title`, `creator_id`, `creator_title`, `reference_tier`, `published_at_ms`, `age_days`, `duration_sec`, `view_count`, `outlier_ratio`, `thumbnail_url`, `score`, `selection_reason`).

### 2.2 Parité CLI / RPC / SSOT
1. **CLI (`src/agent_cli/creators.rs` + `src/agent_cli.rs`) :**
   - `creators references top3 [--channel-id <id>] [--count <n>] [--window-days <n>]`
2. **JSON-RPC (`src/ui_bridge/creators_radar.rs` + `src/ui_bridge/handlers.rs`) :**
   - `creators.references.top3` (`channelId?`, `count?`, `windowDays?`)
3. **Registre SSOT (`src/agent_registry/catalog_cli_creators.rs`) :**
   - Enregistrer `cli.creators.references.top3` (RPC `creators.references.top3`, `RiskLevel::Read`, mots-clés `"references"`, `"top3"`, `"recent"`, `"benchmark"`, `"comparaison"`, `"niche"`).

---

## 3. Étape 3 — Lecture YouTube Sans Téléchargement dans `Vues du Studio → Comparaison`

### 3.1 Extension du Catalogue de Comparaison (`src/ui_bridge/studio_comparison.rs`)
1. Dans `handle_comparison_catalog(project_id, params)` :
   - Résoudre la chaîne (`channel_id`) du projet actif via `WorkspaceHubStore` (repli : chaîne active).
   - Appeler `select_niche_reference_pack(&channel_id, 6, 90, 240)` (les 3 premiers portent `recommendedRank: Some(1|2|3)`).
   - Ajouter ces vidéos au tableau `candidates` avec :
     - `id`: `"yt:<youtube_video_id>"`
     - `origin`: `"niche_youtube_references"`
     - `sourceType`: `"youtube"` *(les fichiers locaux gardent `sourceType: "local"` par défaut pour 100 % de rétrocompatibilité)*
     - `label`: `"{creatorTitle} — {title}"`
     - `path`: `video_url`
     - `youtubeVideoId`: `youtube_video_id`
     - `embedUrl`: `"https://www.youtube-nocookie.com/embed/{youtube_video_id}?rel=0&modestbranding=1&enablejsapi=1"`
     - `thumbnailUrl`: `thumbnail_url`
     - `creatorTitle`: `creator_title`
     - `referenceTier`: `reference_tier`
     - `outlierRatio`: `outlier_ratio`
     - `publishedAtMs`: `published_at_ms`
     - `recommendedRank`: `Option<u32>` (`1`, `2`, `3` pour le Top 3 récent de la niche)
     - `durationUs`: `duration_sec * 1_000_000`, `width: 1920`, `height: 1080`, `fpsNum: 30`, `fpsDen: 1`.
   - Retourner aussi dans la réponse `top3ReferenceIds: Vec<String>` (les IDs des 3 vidéos recommandées).

### 3.2 Nouveau Composant `ReferenceYoutubeEmbed.svelte` (`<= 7 Ko`) & Intégration Comparaison
1. **`resources/ui-v2/src/lib/types.ts` :**
   - Étendre `ReferenceMediaCandidate` avec les champs optionnels rétrocompatibles (`sourceType?: 'local' | 'youtube'`, `youtubeVideoId?: string`, `embedUrl?: string`, `thumbnailUrl?: string`, `creatorTitle?: string`, `referenceTier?: string`, `outlierRatio?: number`, `publishedAtMs?: number`, `recommendedRank?: number | null`, `origin: 'project_references' | 'composition_assets' | 'niche_youtube_references'`).
2. **Nouveau composant `resources/ui-v2/src/components/studio/ReferenceYoutubeEmbed.svelte` (`<= 7 Ko`) :**
   - Reçoit `{ source: ReferenceMediaCandidate; playing: boolean; muted: boolean; seekNonce: number; seekSec: number; onOpenInBrowser: () => void }`.
   - Rend `<iframe src={embedSrc} title={source.label} allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture" allowfullscreen>` dans le cadre 16:9.
   - Pilote le lecteur YouTube sans aucun SDK externe via `iframe.contentWindow.postMessage(JSON.stringify({ event: 'command', func, args }), '*')` :
     - `playing` → `'playVideo'` / `'pauseVideo'`,
     - `muted` → `'mute'` / `'unMute'`,
     - `seekNonce` changé → `'seekTo'` `[seekSec, true]`.
   - Affiche une mini-barre discrète en surimpression basse (ou footer de carte) : badge **`YouTube · Sans téléchargement`** + ratio (`×{outlierRatio}`) + bouton discret **« Ouvrir dans Navigateur »** (si le créateur a bloqué l'embed iframe).
3. **`resources/ui-v2/src/lib/comparison.svelte.ts` :**
   - Ajouter `top3ReferenceIds = $state<string[]>([])` et `loadTop3NicheReferences()`: charge en 1 clic les 3 vidéos recommandées de la niche dans les slots 0, 1, 2 et passe `visibleCount = 3` (avec `focusedSlot = null`).
   - Adapter `playSlot`, `pauseSlot`, `seekSlot`, `syncAudioMuteState` pour fonctionner aussi sur les slots `sourceType === 'youtube'` (incrémente un `youtubeSeekNonce` sur le slot pour que `ReferenceYoutubeEmbed` envoie `seekTo` / `playVideo` / `pauseVideo` / `mute`).
4. **`resources/ui-v2/src/components/studio/ReferenceSlotCard.svelte` :**
   - Dans le menu déroulant **Médias**, ajouter en premier la section **`Références récentes de la niche (YouTube · sans téléchargement)`** affichant le badge `#1` / `#2` / `#3`, le pôle (`FR` / `US` / `↗`) et le ratio d'outlier.
   - Dans `.cmp-video-box`, si `slot.source.sourceType === 'youtube'`, rendre `<ReferenceYoutubeEmbed ... />` à la place de `<video>`.
   - Dans l'état vide `.cmp-video-placeholder`, si `nicheYoutubeCandidates.length > 0`, proposer un bouton secondaire direct **`Charger une réf. YouTube`** à côté de *Importer une vidéo*.
5. **`resources/ui-v2/src/components/studio/StudioComparisonView.svelte` :**
   - Dans la barre d'outils supérieure `.cmp-bar`, ajouter un bouton discret **`Top 3 Niche (YouTube)`** (désactivé uniquement si `comparison.top3ReferenceIds.length === 0`) qui appelle `comparison.loadTop3NicheReferences()`.

---

## 4. Étape 4 — Tests Unitaires Hors-Ligne & Portes de Validation (`--jobs 2`)

### 4.1 Tests unitaires hors-ligne exigés (minimum 6 nouveaux tests)
1. **`max_static_span_merges_identical_asset_split_and_ignores_hidden_tracks`** (`src/active_planner/verifier/composition.rs` ou `tests.rs`) :
   - Crée 2 `ImageClip` contigus (0–3 s et 3–6 s) sur la même piste avec le même `asset_id` et 0 keyframe/action, plus un `TextClip` sur une piste `"Script"` masquée (`visible: false`) → vérifie `max_static_span_sec == Some(6.0)` (le contournement `split` est bloqué !).
   - Ajoute ensuite 2 keyframes de scale distincts sur le 2e clip → vérifie que `max_static_span_sec <= 3.0`.
2. **`new_quality_checks_verify_distinct_assets_motion_audio_and_contact_sheet`** (`src/active_planner/tests.rs`) :
   - Vérifie `min_distinct_visual_assets`, `min_motion_animations`, `min_audio_layers`, et `preview_contact_sheet_clean` (échec si piste `Script` visible ou asset manquant, succès une fois corrigé).
3. **`skip_step_rejects_mandatory_step_without_human_decision_and_complete_enforces_order`** (`src/active_planner/tests.rs`) :
   - Vérifie que `skip_step` renvoie `mandatory_step_cannot_be_skipped` sur une étape ayant des `auto_checks` sans décision humaine résolue, et que `complete_step` renvoie `step_out_of_order` sur une étape `pending` future.
4. **`reference_pack_selects_top3_recent_across_tri_tiers_and_relaxes_window_when_needed`** (`src/creators_radar/reference_pack.rs`) :
   - Vérifie le filtrage des Shorts, le seuil `>= 240 s`, la diversité Tri-Pôles (3 créateurs distincts `FR + US + Rising`), et le repli progressif 90 j → 180 j (`window_relaxed == true`).
5. **`comparison_catalog_includes_niche_youtube_references_without_local_download`** (`src/ui_bridge/studio_comparison.rs`) :
   - Vérifie que `handle_comparison_catalog` retourne bien `origin: "niche_youtube_references"`, `sourceType: "youtube"`, `embedUrl` (`youtube-nocookie.com`) et `top3ReferenceIds`.

### 4.2 Portes de Validation Séquentielles (`--jobs 2`)
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error, 0 warning**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 active_planner -- --test-threads=1`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 creators_radar -- --test-threads=1`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 studio_comparison -- --test-threads=1`
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 agent_registry -- --test-threads=1`
8. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests -- --test-threads=1`
9. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**
10. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0**

### 4.3 Smoke Test Réel sur les 3 Niches Calibrées
Une fois le binaire debug compilé, exécuter `creators references top3` sur Niche #1 (`Business & Tech`) et vérifier dans `LOT-QG1-REPORT.md` :
- 3 vidéos récentes sélectionnées sur 3 créateurs distincts avec `embed_url` valide (`youtube-nocookie.com`), `ready: true`, `0` Short,
- tailles exactes de tous les fichiers créés/modifiés (`0` fichier protégé touché, `0` Rust `> 200 Ko`, `0` UI v2 `> 45 Ko`),
- sorties exactes des 10 portes et `git status --short`.
