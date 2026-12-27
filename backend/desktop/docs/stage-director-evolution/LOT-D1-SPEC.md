# LOT-D1-SPEC — Socle Sémantique Rust (`stage_director.rs`), Actions Déclaratives en Barres, Caméra/Focus Unifiés & Mode Plateau UI v2

> **Destinataire :** Agent d'implémentation local.  
> **Date :** 2026-12-10  
> **Plan parent :** `native/track-content-desktop/docs/stage-director-evolution/MASTER-PLAN.md`  
> **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/stage-director-evolution/LOT-D1-REPORT.md`

---

## 0. Inventaire exact des fichiers & Garde-fous stricts

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o)
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` (31 917 o)

### Plafond critique sur `StudioPreviewStage.svelte`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` pèse actuellement **43 673 octets**.
- Toute la logique mathématique d'évaluation de scène doit résider dans `motionStageHelpers.ts` : les ajouts dans `StudioPreviewStage.svelte` ne doivent pas dépasser **15 lignes** afin que le fichier reste **strictement < 44 800 octets**.

### Nouveaux fichiers à créer
1. `native/track-content-desktop/src/editing_studio/stage_director.rs` *(modèle SSOT, validation, évaluation déterministe des actions, caméra unifiée, profondeur Z, focus DoF et ordre `behind_characters` — < 28 Ko)*
2. `native/track-content-desktop/src/ui_bridge/studio_stage_ops.rs` *(mutations atomiques et handlers JSON-RPC `studio.stage.*` — < 24 Ko)*
3. `native/track-content-desktop/src/agent_cli/editing_studio/stage_director.rs` *(commandes CLI `editing-studio stage *` avec contrôle `expected_revision` — < 18 Ko)*
4. `native/track-content-desktop/src/agent_registry/catalog_cli_stage.rs` *(enregistrement des 6 commandes CLI `stage` dans le registre SSOT — < 14 Ko)*
5. `native/track-content-desktop/schemas/stage-director-patch.v1.schema.json` *(schéma JSON v1 de validation des patches Stage Director)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/motionStageHelpers.ts` *(types TS, catalogue d'actions, courbes unifiées et évaluateurs live — < 14 Ko)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionStageCastPanel.svelte` *(panneau gauche Distribution par rôle sémantique + détection flottement sol — < 14 Ko)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionStageInspector.svelte` *(inspecteur droit contextuel : Caméra & Focus optique + Profondeur Z + `Derrière les personnages` + Actions rapides — < 18 Ko)*
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionActionBarsTimeline.svelte` *(timeline basse d'Actions déclaratives en barres glissables/étirables + piste Caméra — < 20 Ko)*
10. `native/track-content-desktop/resources/ui-v2/src/styles/studio-stage-director.css` *(styles dédiés Mode Plateau 100 % `tokens.css` Clair & Sombre — < 12 Ko)*

### Fichiers existants à modifier
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(exposer `pub mod stage_director;` et ses symboles publics)*
2. `native/track-content-desktop/src/editing_studio/composition.rs` *(ajouter les 3 champs `#[serde(default)]` sur `Composition`, appeler `validate_stage_director` dans `validate()` et `prune_stale_stage_refs` dans `normalize_linked_clip_groups`)*
3. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod studio_stage_ops;`)*
4. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router `m if m.starts_with("studio.stage.")` vers `studio_stage_ops::dispatch`)*
5. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(déclarer `pub mod stage_director;` et ajouter les routes dans `COMMANDS`)*
6. `native/track-content-desktop/src/agent_cli.rs` *(router `"editing-studio" => ["stage", rest @ ..]` vers `editing_studio::stage_director::handle_stage_cli(rest)` et documenter dans `print_help()`)*
7. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"stage-director-patch.v1"` dans `SCHEMAS`)*
8. `native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` *(inclure `super::catalog_cli_stage::cli_stage_commands()`)*
9. `native/track-content-desktop/src/agent_registry/tests.rs` *(vérifier les 6 commandes `cli.editing_studio.stage.*` dans `agent_full_coverage_contract`)*
10. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer tous les nouveaux sous-modules Rust et UI v2 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
11. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(ajouter les types TS `ClipStageMeta`, `StageActionClip`, `StageCameraTrack` sur `Composition`)*
12. `native/track-content-desktop/resources/ui-v2/src/lib/motionWorkspace.svelte.ts` *(ajouter `workspaceMode: 'stage' | 'pro'`, `cameraRecordArmed`, `timelineMode: 'actions' | ...` et les méthodes RPC `studio.stage.*`)*
13. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/MotionCanvasRibbon.svelte` *(ajouter le sélecteur segmenté `[ 🎬 Plateau | ✦ Pro ]`, le badge Focus actif et le bouton `● REC Caméra`)*
14. `native/track-content-desktop/resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` *(monter les panneaux Plateau quand `workspaceMode === 'stage'` et conserver l'atelier Pro intact quand `workspaceMode === 'pro'`)*
15. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(brancher `applyStageVisualEvaluation` depuis `motionStageHelpers.ts` sur `layerTransformStyle` et `overlayKeyframeStyle`, <= 15 lignes ajoutées)*

### Règles de qualité non négociables
- **Zéro `#[allow(dead_code)]` ajouté.**
- **Zéro warning `cargo clippy --all-targets -- -D warnings`.**
- **0 fichier Rust > 200 Ko** (`204 800` o) ; **0 fichier UI v2 > 45 Ko** (`46 080` o) ; `StudioPreviewStage.svelte` **< 44 800 o**.
- **Thèmes Clair & Sombre :** utiliser exclusivement les variables CSS de `tokens.css` (`var(--bg-panel)`, `var(--bg-app)`, `var(--bg-surface-hover)`, `var(--text-primary)`, `var(--text-secondary)`, `var(--text-muted)`, `var(--accent)`, `var(--accent-soft)`, `var(--separator)`, `var(--error)`).

---

## Étape 1 — Modèle Sémantique Rust & Évaluation Déterministe (`src/editing_studio/stage_director.rs`)

### 1.1 Structures de données (`#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]`)

1. **`StageSemanticRole`** (`#[serde(rename_all = "snake_case")]`, `Default` = `Prop`) :
   - `Background` (Décor / Arrière-plan)
   - `Prop` (Objet / Élément)
   - `Character` (Personnage détouré)
   - `Title` (Titre / Habillage texte)

2. **`ClipStageMeta`** (`#[serde(default)]`) :
   ```rust
   pub struct ClipStageMeta {
       pub role: StageSemanticRole,
       /// Profondeur Z normalisée : -1.0 (fond lointain) .. 0.0 (plan neutre) .. +1.0 (premier plan proche)
       pub z_depth: f32,
       /// Décalage vertical de référence au sol en % (0.0 = défaut)
       pub ground_offset_y: f32,
       /// Pour un TextClip : résout automatiquement l'ordre Z derrière les calques typés `Character`
       pub behind_characters: bool,
   }
   ```

3. **`StageActionKind`** (`#[serde(rename_all = "snake_case")]`) :
   - `RiseIn` (montée douce depuis le bas + fondu)
   - `SlideLeft` (glissement depuis la gauche)
   - `SlideRight` (glissement depuis la droite)
   - `DropIn` (descente souple depuis le haut)
   - `ScalePop` (apparition avec mise à l'échelle)
   - `ZoomPush` (poussée lente continue sur la durée de la barre)
   - `FloatIdle` (flottement organique léger)

4. **`StageUnifiedEasing`** (`#[serde(rename_all = "snake_case")]`, `Default` = `Smooth`) :
   - `Smooth` (`CubicBezier(0.42, 0.0, 0.58, 1.0)`)
   - `Snappy` (`CubicBezier(0.20, 0.90, 0.25, 1.0)`)
   - `ExpoOut` (`CubicBezier(0.16, 1.0, 0.30, 1.0)`)
   - `Linear` (`Linear`)
   - `Overshoot` (`CubicBezier(0.34, 1.56, 0.64, 1.0)`)
   - Exposer `pub fn eval_eased(self, t: f64) -> f64` (résolution exacte de la courbe de Bézier cubique sur `t.clamp(0.0, 1.0)`).

5. **`StageActionClip`** :
   ```rust
   pub struct StageActionClip {
       pub action_id: String,
       pub target_clip_id: String,
       pub kind: StageActionKind,
       pub start_us: i64,
       pub duration_us: i64,
       #[serde(default)]
       pub easing: StageUnifiedEasing,
       /// Intensité normalisée (défaut 1.0, plage 0.1..=3.0)
       #[serde(default = "default_stage_intensity")]
       pub intensity: f32,
   }
   ```

6. **`StageFocusMode`**, **`StageCameraKey`** & **`StageCameraTrack`** :
   ```rust
   #[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
   #[serde(tag = "mode", rename_all = "snake_case")]
   pub enum StageFocusMode {
       #[default]
       AllSharp,
       Clip { clip_id: String },
       ManualZ { z: f32 },
   }

   #[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
   pub struct StageCameraKey {
       pub frame: u32,
       pub pan_x: f64,
       pub pan_y: f64,
       pub zoom: f64,
       #[serde(default)]
       pub tilt_deg: f64,
   }

   #[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
   pub struct StageCameraTrack {
       #[serde(default)]
       pub focus_mode: StageFocusMode,
       /// Intensité du flou de profondeur de champ (0.0 ..= 1.0, défaut 0.45)
       #[serde(default = "default_stage_aperture")]
       pub aperture: f32,
       /// Courbe globale unique appliquée conjointement à Pan X, Pan Y, Zoom et Inclinaison
       #[serde(default)]
       pub unified_easing: StageUnifiedEasing,
       #[serde(default)]
       pub keyframes: Vec<StageCameraKey>,
   }
   ```

### 1.2 Fonctions d'évaluation & validation dans `stage_director.rs`
- `pub fn validate_stage_director(comp: &super::Composition) -> Result<(), String>` :
  - Vérifie que `clip_stage_meta` a `z_depth` fini dans `[-1.0, 1.0]` et `ground_offset_y` fini dans `[-100.0, 100.0]`.
  - Vérifie que chaque `StageActionClip` a `action_id` et `target_clip_id` non vides, `start_us >= 0`, `duration_us >= 50_000`, `intensity` fini dans `[0.1, 3.0]`.
  - Vérifie que `stage_camera.aperture` est fini dans `[0.0, 1.0]`, et que chaque `StageCameraKey` a `pan_x`/`pan_y`/`tilt_deg` finis et `zoom` fini dans `[0.25, 4.0]`.
- `pub fn compute_effective_stage_z_index(base_track_z: i32, meta: Option<&ClipStageMeta>, min_character_z: Option<i32>) -> i32` :
  - Si `meta` a `behind_characters == true` et qu'un calque `Character` est actif à `min_character_z`, retourne `min_character_z.unwrap() - 1` (garantissant que le texte passe derrière le personnage sans toucher l'ordre des pistes).
- `pub fn compute_clip_dof_blur_px(clip_z: f32, focus_z: Option<f32>, aperture: f32) -> f32` :
  - Retourne `0.0` si `focus_z.is_none()` ou `aperture <= 0.001` ; sinon `((clip_z - focus_z.unwrap()).abs() * aperture * 14.0).clamp(0.0, 18.0)`.
- `pub fn evaluate_stage_camera_at(track: &StageCameraTrack, frame: u32) -> (f64, f64, f64, f64)` :
  - Interpole `(pan_x, pan_y, zoom, tilt_deg)` entre les clés encadrantes en utilisant `track.unified_easing.eval_eased(progress)`.
- `pub fn evaluate_stage_clip_delta(actions: &[StageActionClip], clip_id: &str, playhead_us: i64, comp_width: u32, comp_height: u32) -> (f64, f64, f64, f64)` :
  - Calcule le cumul `(dx, dy, scale_mul, opacity_mul)` des actions actives sur `clip_id` à `playhead_us`.

### 1.3 Intégration dans `src/editing_studio/composition.rs` & `mod.rs`
- Dans `Composition` (`composition.rs`), ajouter à la fin des champs (avec `#[serde(default)]` pour préserver `COMPOSITION_SCHEMA_VERSION = 13` et tous les JSON existants) :
  ```rust
  #[serde(default)]
  pub clip_stage_meta: BTreeMap<String, super::stage_director::ClipStageMeta>,
  #[serde(default)]
  pub stage_actions: Vec<super::stage_director::StageActionClip>,
  #[serde(default)]
  pub stage_camera: super::stage_director::StageCameraTrack,
  ```
- Ajouter `pub fn prune_stale_stage_refs(&mut self)` sur `Composition` (retire de `clip_stage_meta` et `stage_actions` les `clip_id` qui ne satisfont plus `self.clip_exists(id)`) et l'appeler dans `normalize_linked_clip_groups(&mut self)`.
- Appeler `super::stage_director::validate_stage_director(self)?;` dans `Composition::validate(&self)`.

---

## Étape 2 — RPC `studio.stage.*`, CLI `editing-studio stage *`, Schéma v1 & Registre Agent

### 2.1 Handlers RPC (`src/ui_bridge/studio_stage_ops.rs`) + Dispatch (`studio_dispatch.rs`)
Exposer les 6 méthodes RPC suivantes sous `studio.stage.*` :
1. **`studio.stage.set_clip_meta`** : `{ compositionId, clipId, role?, zDepth?, groundOffsetY?, behindCharacters? }` -> met à jour `comp.clip_stage_meta` (rôle par défaut inféré si absent : `Title` pour `TextClip`, `Background` si track 0 et >1 calque, sinon `Prop`), appelle `prune_stale_stage_refs()` et `validate()`.
2. **`studio.stage.upsert_action`** : `{ compositionId, actionId?, targetClipId, kind, startUs, durationUs, easing?, intensity? }` -> crée ou met à jour une `StageActionClip` et retourne `actionId`.
3. **`studio.stage.delete_action`** : `{ compositionId, actionId }` -> supprime l'action correspondante.
4. **`studio.stage.set_camera`** : `{ compositionId, focusMode?, aperture?, unifiedEasing?, keyframes?, upsertKey?, clearKeys? }` -> met à jour `comp.stage_camera` (permet à la fois le remplacement complet des clés, l'ajout d'une pose à `frame` via `upsertKey` pour le mode `● REC`, ou la réinitialisation via `clearKeys: true`).
5. **`studio.stage.apply_patch`** : `{ compositionId, patch }` -> valide et applique atomiquement un objet conforme à `stage-director-patch.v1` (`clip_stage_meta`, `stage_actions`, `stage_camera`).
6. **`studio.stage.export_patch`** : `{ compositionId }` -> retourne `{ patch }` sérialisé au format `stage-director-patch.v1`.

### 2.2 Schéma JSON v1 (`schemas/stage-director-patch.v1.schema.json`)
- Créer `native/track-content-desktop/schemas/stage-director-patch.v1.schema.json` avec `"schema_version": { "const": "stage-director-patch.v1" }`, `clip_stage_meta`, `stage_actions`, `stage_camera`.
- L'enregistrer dans `src/agent_cli/schemas.rs` (`"stage-director-patch.v1"`).

### 2.3 CLI (`src/agent_cli/editing_studio/stage_director.rs`) & Registre (`src/agent_registry/catalog_cli_stage.rs`)
- Routes CLI sous `editing-studio stage` (avec contrôle optimiste `expected_revision` + notification `cli_notify::notify_composition_changed`) :
  - `editing-studio stage show <project-id> <composition-id>`
  - `editing-studio stage clip-meta <request.json>`
  - `editing-studio stage action-upsert <request.json>`
  - `editing-studio stage action-delete <request.json>`
  - `editing-studio stage camera-set <request.json>`
  - `editing-studio stage apply-patch <request.json>`
- Enregistrer ces 6 commandes dans `src/agent_registry/catalog_cli_stage.rs` (`cli.editing_studio.stage.show`, `cli.editing_studio.stage.clip_meta`, `cli.editing_studio.stage.action_upsert`, `cli.editing_studio.stage.action_delete`, `cli.editing_studio.stage.camera_set`, `cli.editing_studio.stage.apply_patch`) avec leurs `ui_rpc_equivalents` et `typical_next`.

---

## Étape 3 — Interface UX/UI du Mode Plateau (`Motion & Vector`)

### 3.1 Store & Évaluateurs Frontend (`motionWorkspace.svelte.ts` & `motionStageHelpers.ts`)
1. Dans `motionWorkspace.svelte.ts` :
   - Ajouter `workspaceMode = $state<'stage' | 'pro'>('stage')` et `cameraRecordArmed = $state<boolean>(false)`.
   - Étendre `MotionTimelineMode` en `'actions' | 'tracks' | 'dopesheet' | 'graph'` (défaut `'actions'` quand `workspaceMode === 'stage'`, `'tracks'` quand `workspaceMode === 'pro'`).
   - Ajouter `setWorkspaceMode(mode: 'stage' | 'pro')` qui bascule proprement `workspaceMode` et aligne `timelineMode` (`'actions'` en `stage`, `'tracks'` si on était sur `'actions'` en passant en `pro`).
   - Ajouter les méthodes RPC : `setClipStageMeta(...)`, `upsertStageAction(...)`, `deleteStageAction(...)`, `setStageCamera(...)`, `recordCameraPoseAtPlayhead(...)`, `applyStagePatch(...)`.
2. Dans `motionStageHelpers.ts` (< 14 Ko) :
   - Implémenter les évaluateurs purs strictement alignés sur `stage_director.rs` (`evaluateStageVisualLayer`, `evaluateStageOverlayLayer`, `computeStageDofBlurPx`, `resolveFocusZ`, `detectFloatingGroundWarning`).
   - Définir le catalogue UX des 7 actions (`rise_in` -> « Montée douce », `slide_left` -> « Glisser depuis gauche », `slide_right` -> « Glisser depuis droite », `drop_in` -> « Descente souple », `scale_pop` -> « Apparition échelle », `zoom_push` -> « Zoom subtil », `float_idle` -> « Flottement organique ») et les 5 courbes unifiées (`Smooth`, `Snappy`, `Expo Out`, `Linear`, `Overshoot`).

### 3.2 Ruban Supérieur (`MotionCanvasRibbon.svelte`) & Workspace (`StudioMotionWorkspace.svelte`)
1. Dans `MotionCanvasRibbon.svelte`, tout à gauche avant le fil d'Ariane :
   - Ajouter un contrôle segmenté accessible (`role="tablist"`) :
     - **`Plateau`** (`workspaceMode === 'stage'`)
     - **`Pro`** (`workspaceMode === 'pro'`)
   - En mode `Plateau`, afficher à droite du ruban :
     - Un sélecteur rapide **`Focus : [Tout net ▾ | ...]`**,
     - Un bouton **`● REC Caméra`** (avec état actif rouge `var(--error)` quand `cameraRecordArmed` est vrai).
2. Dans `StudioMotionWorkspace.svelte` :
   - Quand `motionWorkspace.workspaceMode === 'stage'` :
     - Masquer `MotionToolRail` et les tiroirs techniques Illustrator ; afficher `<MotionStageCastPanel />` à gauche, `<StudioPreviewStage ... />` au centre (avec contour visuel subtil `.is-camera-rec` quand `cameraRecordArmed` est actif), `<MotionStageInspector />` à droite, et `<MotionActionBarsTimeline />` en bas (avec onglet `Actions` actif + accès rapide aux onglets `Pistes`, `Dope Sheet`, `Courbes`).
   - Quand `motionWorkspace.workspaceMode === 'pro'` :
     - Conserver **100 % à l'identique** le comportement existant (Plume, Nœuds, Masques, Dope Sheet, Courbes, Studio+).

### 3.3 Panneau Distribution (`MotionStageCastPanel.svelte`), Inspecteur (`MotionStageInspector.svelte`) & Timeline d'Actions (`MotionActionBarsTimeline.svelte`)
1. **`MotionStageCastPanel.svelte` (248 px)** :
   - Liste les éléments visuels et textes de la composition groupés par rôle (`Personnages`, `Objets`, `Décors`, `Textes`).
   - Clic sur une ligne -> sélectionne le clip sur le canevas ; clic sur sa pastille de rôle -> fait cycler ou choisir `Personnage` / `Objet` / `Décor` via `setClipStageMeta`.
   - Si `detectFloatingGroundWarning` signale qu'un personnage ou objet flotte au-dessus du sol, affiche une micro-pilule `⚠ Flotte` avec bouton 1-clic `Poser` (`groundOffsetY = 0`, alignement bas).
   - Boutons rapides en bas du panneau : `+ Texte` et `+ Image / Média`.
2. **`MotionStageInspector.svelte` (304 px)** :
   - **Carte 1 — Caméra & Focus Optique :**
     - Sélecteur `Focus sur` (`Tout net`, chaque calque de la scène, ou `Profondeur Z manuelle`),
     - Curseur `Flou arrière-plan (Ouverture)` `0 % .. 100 %`,
     - Sélecteur **`Courbe caméra unifiée (1 courbe globale)`** (`Smooth`, `Snappy`, `Expo Out`, `Linear`, `Overshoot`),
     - Bouton **`● Enregistrer pose caméra ici`** (ou enregistrement automatique à chaque déplacement/zoom sur le canevas quand `cameraRecordArmed` est actif) + bouton `Réinitialiser caméra`.
   - **Carte 2 — Mise en scène de l'élément sélectionné :**
     - Boutons de rôle segmentés (`Personnage` | `Objet` | `Décor`),
     - Curseur **`Profondeur Z (Loin -1.0 ↔ +1.0 Près)`** avec badge temps réel (`Net` si distance au focus < 0.08, sinon `Flou {px} px`),
     - Si `TextClip` sélectionné : interrupteur mis en valeur **`Derrière les personnages`** (`behind_characters`) + boutons de style rapide (`Word Pop`, `Bandeau surligné`).
   - **Carte 3 — Mouvements rapides (+ Action) :**
     - Grille de boutons 1-clic (`Montée douce`, `Glisser ←`, `Glisser →`, `Apparition`, `Zoom subtil`, `Flottement`) qui posent immédiatement une barre à `playheadUs`.
3. **`MotionActionBarsTimeline.svelte`** :
   - Affiche la règle temporelle synchronisée sur `studio.playheadUs` et `studio.durationUs`.
   - **Piste 0 (épinglée en haut) — `🎬 Caméra` :** affiche les losanges de poses caméra enregistrées et la pilule de courbe globale active.
   - **Pistes suivantes (1 par élément de scène) :** affiche chaque `StageActionClip` sous forme de **barre horizontale colorée** :
     - Glisser le corps de la barre = déplace `start_us` ;
     - Glisser la poignée gauche ou droite = ajuste `duration_us` (plus lent / plus rapide) ;
     - Cliquer la barre = sélectionne l'action et permet de changer sa courbe unifiée ou de la supprimer (`Suppr`).

### 3.4 Aperçu Live dans `StudioPreviewStage.svelte` (<= 15 lignes ajoutées)
- Importer `applyStageVisualEvaluation` et `applyStageOverlayEvaluation` depuis `./motion-workspace/motionStageHelpers`.
- Dans `layerTransformStyle` et `overlayKeyframeStyle`, appliquer le décalage d'action, la caméra unifiée pondérée par `z_depth`, le flou optique DoF (`blur(...)`) et le `zIndex` calculé (`behind_characters`).
- Vérifier que la taille finale de `StudioPreviewStage.svelte` reste **strictement < 44 800 octets**.

---

## Étape 4 — Portes de Validation Obligatoires (Séquentielles)

Exécuter dans cet ordre exact et consigner tous les résultats et tailles exactes en octets dans **`native/track-content-desktop/docs/stage-director-evolution/LOT-D1-REPORT.md`** :

1. **Vérification des fichiers protégés & tailles :**
   - `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` (44 995 o) et `state.svelte.ts` (31 917 o) intacts.
   - `StudioPreviewStage.svelte` **strictement < 44 800 octets** ; **0 fichier UI v2 > 45 Ko** ; **0 fichier Rust > 200 Ko** (hors `storage.rs`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`** -> **code 0 (0 erreur, `dist/index.html` synchronisé)**.
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** -> **code 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** -> **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**.
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** -> **code 0 (100 % PASS, incluant les tests unitaires `stage_director`, `studio_stage_ops`, `agent_full_coverage_contract` et `parity_contract_tests`)**.
6. **Smoke test CLI réel :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage camera" --limit 5` -> retourne `cli.editing_studio.stage.camera_set` et `cli.editing_studio.stage.apply_patch`.
