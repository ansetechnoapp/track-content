# LOT-X6-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-X6

Date : 2026-12-17  
Périmètre audité : **100 % des 11 nouveaux fichiers + fichiers modifiés du Lot X6** (`LOT-X6-REPORT.md`, `subject_mask.rs`, `subject_fx.rs`, `auto_reframe.rs`, `studio_x6_ops.rs`, `agent_cli/editing_studio/subject_reframe.rs`, `studioX6.svelte.ts`, `StudioSubjectReframeBar.svelte`, 3 schémas JSON v1, `thumbnail_composer.rs`, `FrameReviewThumbnailComposer.svelte`, `StudioMontageView.svelte`, `catalog.rs`, `catalog_sources.rs`, `studio_dispatch.rs`, `workspace_leases/guard.rs`, `catalog_cli_studio_ext.rs`, `parity_contract_tests.rs`, `schemas.rs`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (3 critiques fonctionnels + 2 hauts) avant clôture officielle du Lot X6 et lancement du Lot X7 (qui intègre désormais `T29` : Audit Global « Zéro Outil Isolé »).**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **11 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Tailles & hygiène :** tous les fichiers sous plafond (`subject_mask.rs` `15 082 o`, `subject_fx.rs` `12 348 o`, `auto_reframe.rs` `8 811 o`, `studio_x6_ops.rs` `5 969 o`, `subject_reframe.rs` `4 930 o`, `studioX6.svelte.ts` `2 320 o`, `StudioSubjectReframeBar.svelte` `2 142 o`, `tools/subject-mask-onnx.py` `5 648 o`), `0 #[allow(dead_code)]`, `0` warning Clippy, `0` erreur/warning `svelte-check`, `no_unprotected_commands` `7/7`, `Invoke-MaintenanceGate.ps1` `PASS (FAIL: 0, WARN: 0)`.
- **Indexation SSOT X6 (`catalog_cli_studio_ext.rs`, `guard.rs`, 3 schémas v1) :** 4 commandes CLI indexées avec mots-clés FR/EN et `typical_next`, `probe` / `extract` dans `READ_METHODS`.

---

## Correctif 1 (CRITIQUE — Détourage `Thumbnail Studio` est un stub inopérant côté Rust ET côté Svelte) — `thumbnail_composer.rs` & `FrameReviewThumbnailComposer.svelte`

### Défauts constatés dans le code
1. **`src/editing_studio/thumbnail_composer.rs` :** le champ `cutout_subject: bool` a été ajouté sur `ThumbnailExportRequest`, mais `export_thumbnail_to_dir` **ne l'utilise jamais** et écrit en dur `subject_cutout_backend: None` (lignes 478 et 551).
2. **`resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte:372` :** le bouton **`Détourer le sujet (ONNX)`** appelle `onclick={() => void studioX6.probeSubjectMask()}` au lieu d'extraire le détourage réel et de l'appliquer sur la miniature !

### Correction exacte
1. **`src/editing_studio/thumbnail_composer.rs` (`< 28 000 o`) :**
   - En mode `source_image_path` lorsque `req.cutout_subject == true` (hors `dry_run`), appeler `crate::editing_studio::subject_mask::extract_subject_mask(Path::new(src_path), 0, project_dir)` :
     - Ouvrir `mask_res.cutout_path` (`image::open(...).to_rgba8()`), le redimensionner aux dimensions de sortie (`req.width × req.height`, même cadrage `cover` que l'image de fond), puis le composer en alpha-blending au premier plan par-dessus le fond flouté/World (et avant le texte/badge).
     - Renseigner `subject_cutout_backend: Some(mask_res.backend)` dans `ThumbnailExportResult`.
   - Ajouter 1 test unitaire dans `thumbnail_composer.rs` avec `cutout_subject: true` vérifiant que `result.subject_cutout_backend.is_some()` et que le PNG généré est valide.
2. **`resources/ui-v2/src/components/studio/frame-review/FrameReviewThumbnailComposer.svelte` :**
   - Remplacer `onclick={() => void studioX6.probeSubjectMask()}` par une fonction `handleCutoutSubject()` qui :
     - Résout le chemin local de l'image source active (ou via `sourceImageUrl` / `frameReview` / `studio` ; afficher un message clair si aucune source locale), appelle `await studioX6.extractSubjectMask(localSourcePath, 0)`, charge le `cutoutPath` via `bridge.mediaUrl(res.cutoutPath)` dans un état `cutoutImage: HTMLImageElement | null`, et le superpose sur le canvas 1280×720 au-dessus du fond flouté (avec un petit indicateur de backend actif + possibilité de désactiver le détourage).

---

## Correctif 2 (CRITIQUE — `a.source_path` au lieu de `a.path` + CLI `auto-reframe` codé en dur à `0.5` + cache dans `%TEMP%`) — `subject_fx.rs`, `studio_x6_ops.rs`, `subject_reframe.rs`, `catalog.rs`

### Défauts constatés dans le code
1. **`subject_fx.rs:64,74,85,95` & `studio_x6_ops.rs:108` :** lisent `a.source_path` au lieu de `a.path`. Or sur les `CompositionAsset` importés dans le Studio, `a.path` contient le vrai chemin média tandis que `a.source_path` est `Option<String>` souvent `None` ! Résultat : ONNX n'est **jamais invoqué** sur les vrais clips et retombe silencieusement sur `fallback_geometric` / `0.5`.
2. **`src/agent_cli/editing_studio/subject_reframe.rs:101–107` :** la commande CLI `editing-studio auto-reframe run` passe une closure factice renvoyant toujours `center_x_norm: 0.5, confidence: 0.35` sans jamais appeler `extract_subject_mask`.
3. **Cache projet ignoré :** `studio_x6_ops.rs`, `subject_reframe.rs` et `catalog.rs` passent tous `None` comme `project_dir` à `extract_subject_mask` / `apply_subject_fx_in_comp`, écrivant le cache dans `%TEMP%/tc_subject_masks` au lieu de `<project_dir>/media/subject_masks/`.

### Correction exacte
1. Créer un helper partagé `pub fn resolve_asset_disk_path(asset: &CompositionAsset) -> &str` (ou dans `subject_mask.rs` / `subject_fx.rs`) retournant :
   `asset.source_path.as_deref().map(str::trim).filter(|s| !s.is_empty() && Path::new(s).is_file()).unwrap_or(asset.path.as_str())`.
2. Créer un helper partagé **`pub fn sample_clip_subject_for_reframe(comp: &Composition, clip_id: &str, time_us: i64, project_dir: Option<&Path>) -> Option<SubjectSample>`** dans `src/editing_studio/auto_reframe.rs` qui résout le chemin média réel via `a.path` / `a.source_path`, calcule le temps source du clip (`(time_us - clip.start_us).max(0) + source_in_us` pour une vidéo, `0` pour une image), appelle `extract_subject_mask(...)` si le fichier existe sur disque, et retombe proprement sur `0.5` uniquement si le fichier est absent.
3. Utiliser ce helper unique **à la fois** dans `studio_x6_ops.rs` (`studio.auto_reframe.run`) et dans `src/agent_cli/editing_studio/subject_reframe.rs` (`run_auto_reframe`) — zéro duplication, parité 100 % CLI = RPC.
4. Résoudre le dossier projet via `crate::editing_studio::proxies::resolve_canonical_project_dir(&project_id).ok()` dans `studio_x6_ops.rs`, `subject_reframe.rs` et `catalog.rs` et le transmettre à `extract_subject_mask` / `apply_subject_fx_in_comp` / `sample_clip_subject_for_reframe`.

---

## Correctif 3 (CRITIQUE — `PolaroidPopout` étire l'image sur `ScaleX` seul + `auto_reframe.rs` ignore `fps` et utilise `Linear` au lieu de `EaseInOut`) — `subject_fx.rs` & `auto_reframe.rs`

### Défauts constatés dans le code
1. **`src/editing_studio/subject_fx.rs:205–221` :** `PolaroidPopout` ajoute des keyframes uniquement sur `AnimationProperty::ScaleX` (`1.0 → 1.06`) sans `AnimationProperty::ScaleY`, déformant horizontalement le sujet.
2. **`src/editing_studio/auto_reframe.rs:43,83,85` :** le paramètre `_fps: f64` est ignoré et remplacé par une division codée en dur `/ 33_333` (faux sur 24/25/60 fps), et `interpolation` utilise `KeyframeInterpolation::default()` au lieu de `EaseInOut` (ou la variante d'adoucissement existante dans `animation.rs`).

### Correction exacte
1. Dans `subject_fx.rs` (`PolaroidPopout`) : émettre aussi les 2 keyframes jumelles sur `AnimationProperty::ScaleY` (`1.0 → 1.06`) en utilisant le `fps` réel de `comp` (`(comp.fps_num.max(1) as f64) / (comp.fps_den.max(1) as f64)`). Mettre à jour le test `catalog_apply_delegates_subject_polaroid_popout` (`comp.keyframes.len() == 4`, 2 `ScaleX` + 2 `ScaleY`).
2. Dans `auto_reframe.rs` (`compute_smoothed_reframe_pan_keyframes`) : utiliser `fps.max(1.0)` pour calculer `frame = (((sample.time_us.max(clip_start_us) as f64) / 1_000_000.0) * fps.max(1.0)).round().max(0.0) as u32` et utiliser `KeyframeInterpolation::EaseInOut` (vérifier le nom exact de la variante dans `src/editing_studio/animation.rs`).

---

## Correctif 4 (HAUT — Fuite `tmp_dir` si FFmpeg échoue dans `subject_mask.rs` & validation de `project_dir` en CLI) — `subject_mask.rs`

### Défaut constaté dans le code
Dans `src/editing_studio/subject_mask.rs:256–280`, `_temp_guard = Some(TempDirGuard(tmp_dir))` est construit **après** l'exécution de FFmpeg et après le `return Err(...)` : en cas d'erreur FFmpeg, le dossier `tc_sm_<key>` n'est jamais nettoyé.

### Correction exacte
Instancier `let guard = TempDirGuard(tmp_dir.clone());` **immédiatement après** `fs::create_dir_all(&tmp_dir)?` et l'assigner à `_temp_guard = Some(guard);` avant d'invoquer `run_scheduled_media_command("ffmpeg", ...)`, afin que `Drop` garantisse le nettoyage sur tous les chemins de sortie (erreur ou succès).

---

## Correctif 5 (HAUT — Test de découvrabilité `agent_registry` manquant + bascule active `Auto Reframe` en UI v2) — `agent_registry/tests.rs` & `StudioSubjectReframeBar.svelte`

### Défauts constatés dans le code
1. `LOT-X6-SPEC.md` §4.6 exigeait un test unitaire dans `agent_registry` prouvant que `agent search` sur `"detourage"`, `"behind people"` et `"shorts 9:16"` remonte les commandes natives X6 (`agent_registry` est resté à `25/25`, le test n'a pas été ajouté).
2. Dans `StudioSubjectReframeBar.svelte` : après `runAutoReframe(true)`, aucun message de confirmation n'informe l'utilisateur de la création de la nouvelle chronologie `9:16`, et le clic sur **`Behind People`** ne transmet pas `textClipId` si le clip sélectionné est un `TextClip`.

### Correction exacte
1. Ajouter dans `src/agent_registry/tests.rs` le test `search_discovers_x6_subject_mask_behind_people_and_auto_reframe` vérifiant que les requêtes `"detourage"`, `"behind people"` et `"shorts 9:16"` retournent respectivement `cli.editing_studio.subject_mask.extract` (ou `.probe`), `cli.editing_studio.subject_fx.apply` et `cli.editing_studio.auto_reframe.run`.
2. Dans `studioX6.svelte.ts` & `StudioSubjectReframeBar.svelte` :
   - Sur `applySubjectFx('behind_people')`, si `studio.selectedClipId` appartient à `studio.activeComp?.text_clips`, le passer comme `textClipId` (et `clipId: undefined` pour cibler automatiquement le clip vidéo/image principal).
   - Après `runAutoReframe(true)`, afficher un court statut de confirmation (`lastNotice`, ex. `"Chronologie Shorts 9:16 créée"` en `var(--success)`) et rafraîchir la liste des compositions si disponible.

---

## Portes de Revalidation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter **`## 5. Revalidation post-audit X6`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X6-REPORT.md` :

1. Vérifier les **11 fichiers protégés** (`0` modification), les tailles exactes via `Get-Item` (tous sous les plafonds de `LOT-X6-SPEC.md` §0), `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/`rgba()` dans UI v2.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0**.
5. Les 10 suites ciblées (`-- --test-threads=1`, toutes `0 failed`) : `subject_mask`, `subject_fx`, `auto_reframe`, `thumbnail_composer` (au moins `5/5`), `catalog`, `workspace_leases`, `agent_registry` (au moins `26/26`), `schemas`, `parity_contract_tests`, `--test no_unprotected_commands` (`7/7`).
6. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` → **`PASS` (`FAIL: 0, WARN: 0`)**.
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` + les 4 smoke tests CLI (`editing-studio subject-mask probe`, `agent search --query "detourage"`, `agent search --query "shorts 9:16"`, `editing-studio catalog search --domain effects --query "Polaroid"`).
