# Spécification d'implémentation — Lot L2 : Canevas interactif & Aides visuelles pro

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Transformer le lecteur central de montage (`StudioPreviewStage.svelte`) en un vrai canevas interactif de montage vidéo (sélection directe, déplacement/échelle/rotation avec guides magnétiques, édition inline du texte, guides Safe Zones 16:9 & gabarits 9:16 TikTok/Reels/Shorts, damier alpha, zoom & panoramique du viewport), avec mutation atomique côté Rust (`setKeyframes`) et zéro régression sur le Lot L1 ni sur les vues `Audio`, `Texte/Audio` et `Comparaison`.
> **Périmètre :** 1 micro-ajout Rust rétrocompatible (`src/ui_bridge/studio_timeline_ops.rs`) + modules UI v2 (`resources/ui-v2/src/` + rebuild `dist/index.html`).

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer (UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewGuidesOverlay.svelte`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewGuidesMenu.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransformOverlay.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview-l2.css`

### Fichiers existants à modifier
1. `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs` *(ajout atomique `setKeyframes` + 1 test unitaire)*
2. `native/track-content-desktop/resources/ui-v2/src/components/Icon.svelte` *(6 nouvelles icônes)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` *(intégration `PreviewGuidesMenu`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(zoom/pan viewport, damier alpha, `liveTransformDraft`, overlays guides & transform, édition texte inline)*
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio.css` *(import `studio-preview-l2.css`)*

### Contrainte stricte de modularité
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko** (`StudioPreviewStage.svelte` doit rester **≤ 36 Ko**).
* Ne pas modifier `studio.svelte.ts` (déjà à 44,2 Ko) : toute la logique L2 réside dans les nouveaux modules sous `src/components/studio/preview/`.

### Fichier de retour obligatoire à créer à la fin
* `native/track-content-desktop/docs/player-evolution/LOT-L2-REPORT.md`

---

## 1. Backend Rust : `setKeyframes` atomique (`src/ui_bridge/studio_timeline_ops.rs`)

Objectif : permettre de persister ensemble `[PositionX, PositionY]` ou `[ScaleX, ScaleY]` (ou `[PositionX, PositionY, ScaleX, ScaleY, RotationDegrees]`) en **un seul appel RPC**, **une seule écriture SQLite** et **une seule entrée Undo** (`Ctrl+Z`), tout en gardant `setKeyframe` (singulier) 100 % intact.

### 1.1 Extraction de helper dans `studio_timeline_ops.rs`
1. Importer `Map` depuis `serde_json` (`use serde_json::{Map, Value, json};`).
2. Extraire le bloc `setKeyframe` existant de `handle_composition_update_clip_extended` dans une fonction privée :
   ```rust
   fn apply_set_keyframe_object(
       composition: &mut Composition,
       clip_id: &str,
       kf_obj: &Map<String, Value>,
   ) -> Result<(), String>
   ```
   *(Conserver exactement la logique existante : `property`, `frame`, `value`, `interpolation` (`Hold` / `Linear` / `CubicBezier` avec `x1`, `y1`, `x2`, `y2`), puis `composition.apply_timeline_edit(&TimelineEdit::SetKeyframe { ... })?;`.)*
3. Dans `handle_composition_update_clip_extended`, remplacer l'ancien bloc par :
   ```rust
   if let Some(kf_obj) = params.get("setKeyframe").and_then(Value::as_object) {
       apply_set_keyframe_object(composition, clip_id, kf_obj)?;
   }
   if let Some(kf_arr) = params.get("setKeyframes").and_then(Value::as_array) {
       for item in kf_arr {
           let kf_obj = item
               .as_object()
               .ok_or_else(|| "Chaque entrée de setKeyframes doit être un objet.".to_owned())?;
           apply_set_keyframe_object(composition, clip_id, kf_obj)?;
       }
   }
   ```
4. Ajouter un test unitaire dans `mod tests` de `studio_timeline_ops.rs` :
   * `set_keyframes_batch_updates_multiple_properties_atomically` : crée une composition via `sample_comp_with_text()`, appelle `apply_set_keyframe_object` pour `PositionX`, `PositionY`, `ScaleX`, `ScaleY`, `RotationDegrees` à `frame: 12`, vérifie `comp.validate().is_ok()` et que les 5 clés sont présentes pour `"text-1"`.

---

## 2. Icônes vectorielles (`src/components/Icon.svelte`)

Ajouter dans `PATHS` de `Icon.svelte` les 6 entrées suivantes (ne modifier aucune icône existante) :

```ts
thirds: '<rect x="3" y="3" width="18" height="18" rx="2"/><line x1="9" y1="3" x2="9" y2="21"/><line x1="15" y1="3" x2="15" y2="21"/><line x1="3" y1="9" x2="21" y2="9"/><line x1="3" y1="15" x2="21" y2="15"/>',
safeZone: '<rect x="2" y="4" width="20" height="16" rx="2"/><rect x="5" y="7" width="14" height="10" rx="1" stroke-dasharray="2 2"/>',
smartphone: '<rect x="6" y="2" width="12" height="20" rx="2"/><line x1="12" y1="18" x2="12.01" y2="18"/>',
checkerboard: '<rect x="3" y="3" width="18" height="18" rx="2"/><rect x="3" y="3" width="6" height="6" fill="currentColor" stroke="none"/><rect x="15" y="3" width="6" height="6" fill="currentColor" stroke="none"/><rect x="9" y="9" width="6" height="6" fill="currentColor" stroke="none"/><rect x="3" y="15" width="6" height="6" fill="currentColor" stroke="none"/><rect x="15" y="15" width="6" height="6" fill="currentColor" stroke="none"/>',
hand: '<path d="M18 11V6a2 2 0 0 0-4 0v4"/><path d="M14 10V4a2 2 0 0 0-4 0v6"/><path d="M10 10.5V6a2 2 0 0 0-4 0v8"/><path d="M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15"/>',
rotateCw: '<polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/>',
```

---

## 3. Helpers purs de géométrie, guides et préférences (`src/components/studio/preview/previewTransformHelpers.ts`)

Créer ce module avec les types et exports exacts suivants :

### 3.1 Préférences d'aides visuelles (`localStorage`)
```ts
export type SocialMaskMode = 'none' | 'tiktok' | 'reels' | 'shorts';

export interface PreviewOverlayPrefs {
  gridThirds: boolean;
  safeZones16x9: boolean;
  socialMask9x16: SocialMaskMode;
  alphaCheckerboard: boolean;
  snapGuidesEnabled: boolean;
}
```
* Clé `localStorage` : `'tc_ui_v2_preview_guides_v1'`.
* `export const DEFAULT_PREVIEW_OVERLAY_PREFS: PreviewOverlayPrefs = { gridThirds: false, safeZones16x9: false, socialMask9x16: 'none', alphaCheckerboard: false, snapGuidesEnabled: true };`
* `export function readPreviewOverlayPrefs(): PreviewOverlayPrefs` (parse sécurisé avec fallback par champ).
* `export function writePreviewOverlayPrefs(prefs: PreviewOverlayPrefs): void`.

### 3.2 Types de transformation live & géométrie de boîte englobante
```ts
export type TransformHandleKind =
  | 'nw' | 'n' | 'ne'
  | 'e' | 'se' | 's' | 'sw' | 'w'
  | 'rotate';

export interface LiveTransformDraft {
  clipId: string;
  kind: 'video' | 'image' | 'text' | 'graphic' | 'quiz';
  /** Utilisé pour video/image (et texte/graphique ayant déjà des clés PositionX/Y). */
  posX?: number;
  posY?: number;
  /** Utilisé pour texte/graphique sans clés PositionX/Y (0..100). */
  xPercent?: number;
  yPercent?: number;
  scaleX?: number;
  scaleY?: number;
  rotationDeg?: number;
}

export interface SnapGuideLine {
  orientation: 'vertical' | 'horizontal';
  /** Position en pourcentage du canevas (0..100). */
  percent: number;
  /** 'center' | 'third' | 'edge' | 'layer' */
  kind: 'center' | 'third' | 'edge' | 'layer';
}

export interface ClipCanvasBox {
  clipId: string;
  kind: 'video' | 'image' | 'text' | 'graphic' | 'quiz';
  /** Centre en pixels de composition (0..comp.width, 0..comp.height). */
  centerX: number;
  centerY: number;
  /** Largeur / hauteur affichées en pixels de composition (incluant ScaleX/ScaleY). */
  width: number;
  height: number;
  /** Largeur / hauteur de base en pixels de composition (à échelle 1.0). */
  baseWidth: number;
  baseHeight: number;
  rotationDeg: number;
  scaleX: number;
  scaleY: number;
  posX: number;
  posY: number;
  xPercent?: number;
  yPercent?: number;
  locked: boolean;
  startUs: number;
}
```

### 3.3 Fonctions pures à exporter
1. **`export function hasPositionKeyframes(comp: ExtendedComposition | null, clipId: string): boolean`**
   * Retourne `true` si `comp?.keyframes` contient au moins une clé `PositionX` ou `PositionY` pour `clipId`.
2. **`export function computeClipCurrentFrame(playheadUs: number, clipStartUs: number, fps: number): number`**
   * Retourne `Math.max(0, Math.round((Math.max(0, playheadUs - clipStartUs) / 1_000_000) * Math.max(1, fps)))`.
3. **`export function computeFittedMediaBaseSize(compWidth: number, compHeight: number, naturalWidth: number, naturalHeight: number, fitMode: 'contain' | 'cover'): { width: number; height: number }`**
   * Si `naturalWidth <= 0 || naturalHeight <= 0 || fitMode === 'cover'`, retourne `{ width: compWidth, height: compHeight }`.
   * Sinon `const s = Math.min(compWidth / naturalWidth, compHeight / naturalHeight); return { width: naturalWidth * s, height: naturalHeight * s };`.
4. **`export function computeSnappedPosition(opts: { rawCenterX: number; rawCenterY: number; boxWidth: number; boxHeight: number; compWidth: number; compHeight: number; otherBoxes: Array<{ centerX: number; centerY: number; width: number; height: number }>; enabled: boolean; thresholdCompPx?: number }): { centerX: number; centerY: number; guides: SnapGuideLine[] }`**
   * Si `!opts.enabled`, retourne `{ centerX: rawCenterX, centerY: rawCenterY, guides: [] }`.
   * Seuil par défaut : `threshold = opts.thresholdCompPx ?? Math.max(8, Math.round(Math.min(compWidth, compHeight) * 0.012))`.
   * Cibles verticales X (en px de composition) :
     * Centre canevas `compWidth * 0.5` (`'center'`),
     * Tiers `compWidth / 3`, `compWidth * 2 / 3` (`'third'`),
     * Bords `0`, `compWidth` (`'edge'`),
     * Pour chaque `other` dans `otherBoxes` : `other.centerX`, `other.centerX - other.width / 2`, `other.centerX + other.width / 2` (`'layer'`).
   * Vérifier l'aimantation de 3 points de la boîte déplacée sur X : son centre (`rawCenterX`), son bord gauche (`rawCenterX - boxWidth / 2`) et son bord droit (`rawCenterX + boxWidth / 2`). Prendre la cible la plus proche dans `<= threshold`, ajuster `centerX` et émettre la `SnapGuideLine` verticale correspondante (`percent: (targetX / compWidth) * 100`).
   * Même logique symétrique sur Y (centre `compHeight * 0.5`, tiers `compHeight / 3` & `2/3`, bords `0` & `compHeight`, et `otherBoxes` centre/haut/bas) → ajuster `centerY` et émettre la `SnapGuideLine` horizontale si trouvée.
5. **`export function computeHandleResize(opts: { handle: Exclude<TransformHandleKind, 'rotate'>; dxComp: number; dyComp: number; startScaleX: number; startScaleY: number; baseWidth: number; baseHeight: number; rotationDeg: number; lockAspect: boolean }): { scaleX: number; scaleY: number }`**
   * Projeter le vecteur `(dxComp, dyComp)` dans le repère local du calque en tournant de `-rotationDeg` :
     * `const rad = (-rotationDeg * Math.PI) / 180;`
     * `const localDx = dxComp * Math.cos(rad) - dyComp * Math.sin(rad);`
     * `const localDy = dxComp * Math.sin(rad) + dyComp * Math.cos(rad);`
   * Calculer les signes `sxSign` (`e`/`ne`/`se` → `+1`, `w`/`nw`/`sw` → `-1`, `n`/`s` → `0`) et `sySign` (`s`/`se`/`sw` → `+1`, `n`/`ne`/`nw` → `-1`, `e`/`w` → `0`).
   * Comme le calque est centré sur son origine (`transform-origin: center`), un déplacement d'un bord de `localDx` fait varier la largeur totale de `2 * sxSign * localDx` :
     * `let nextScaleX = sxSign !== 0 ? startScaleX + (2 * sxSign * localDx) / Math.max(1, baseWidth) : startScaleX;`
     * `let nextScaleY = sySign !== 0 ? startScaleY + (2 * sySign * localDy) / Math.max(1, baseHeight) : startScaleY;`
   * Si `lockAspect && sxSign !== 0 && sySign !== 0` (poignée de coin avec `Maj`, ou comportement uniforme si l'appelant demande le verrou par défaut) :
     * Calculer `const ratio = startScaleY / Math.max(0.01, startScaleX);`
     * Prendre l'axe ayant la plus grande variation relative (`Math.abs(nextScaleX - startScaleX) >= Math.abs(nextScaleY - startScaleY)` ? `nextScaleY = nextScaleX * ratio` : `nextScaleX = nextScaleY / Math.max(0.01, ratio)`).
   * Clamper `scaleX` et `scaleY` dans `[0.05, 10.0]` et arrondir à 3 décimales (`Math.round(v * 1000) / 1000`).
6. **`export function computeRotationDegrees(opts: { pointerX: number; pointerY: number; centerScreenX: number; centerScreenY: number; startAngleRad: number; startRotationDeg: number; snap15: boolean }): number`**
   * `const curRad = Math.atan2(pointerY - centerScreenY, pointerX - centerScreenX);`
   * `let deg = startRotationDeg + ((curRad - startAngleRad) * 180) / Math.PI;`
   * Normaliser dans `[-180, 180]` (ou `-360..360`).
   * Si `snap15` (`Maj` maintenu), `deg = Math.round(deg / 15) * 15;` ; sinon `Math.round(deg * 10) / 10`.
   * Retourner `deg`.
7. **`export const ZOOM_PRESETS = ['fit', 0.25, 0.5, 1, 1.5, 2] as const;`**
   * `export type ViewportZoomValue = 'fit' | number;`
   * `export function formatZoomLabel(zoom: ViewportZoomValue): string` → `'Ajuster'` si `'fit'`, sinon `${Math.round(zoom * 100)} %`.

---

## 4. Composant `PreviewGuidesOverlay.svelte`

Rendu en superposition non bloquante (`pointer-events: none`) à l'intérieur de `.stage-frame` (au-dessus des calques visuels/textes, sous les poignées de sélection).

Props :
```ts
let {
  prefs,
  compWidth,
  compHeight,
  snapGuides = [],
}: {
  prefs: PreviewOverlayPrefs;
  compWidth: number;
  compHeight: number;
  snapGuides?: SnapGuideLine[];
} = $props();
```

Éléments rendus conditionnellement :
1. **Grille règle des tiers (`prefs.gridThirds`) :**
   * SVG `viewBox="0 0 100 100" preserveAspectRatio="none"` avec 2 lignes verticales à `33.333`, `66.667` et 2 lignes horizontales à `33.333`, `66.667` (`stroke="rgba(255,255,255,0.38)"`, `stroke-width="0.25"`).
2. **Zones de sécurité 16:9 (`prefs.safeZones16x9`) :**
   * Cadre externe **Action Safe 90 %** (`inset: 5%`, bordure pointillée blanche discrète) + micro-étiquette `ACTION 90%`.
   * Cadre interne **Title Safe 80 %** (`inset: 10%`, bordure pointillée cyan `var(--accent)`) + micro-étiquette `TITRE 80%`.
   * Petite croix centrale (12 px) au milieu `(50%, 50%)`.
3. **Gabarits de zones masquées 9:16 (`prefs.socialMask9x16 !== 'none'`) :**
   * Afficher les zones semi-transparentes rouges/sombres (`rgba(255, 85, 95, 0.20)` + bordure tiretée `rgba(255, 120, 128, 0.55)`) correspondant à l'interface mobile superposée par la plateforme :
     * **`tiktok` :** bandeau haut `0..11%`, colonne droite `right: 0; top: 44%; bottom: 20%; width: 17%` (avatar/like/comment/share), bandeau bas `bottom: 0; height: 20%` (légende + audio).
     * **`reels` :** bandeau haut `0..10%`, colonne droite `right: 0; top: 52%; bottom: 18%; width: 16%`, bandeau bas `bottom: 0; height: 18%`.
     * **`shorts` :** bandeau haut `0..10%`, colonne droite `right: 0; top: 48%; bottom: 16%; width: 16%`, bandeau bas `bottom: 0; height: 16%`.
   * Micro-badge discret en haut au centre indiquant la plateforme active (`Zone UI TikTok` / `Zone UI Reels` / `Zone UI Shorts`), et si `compWidth > compHeight` (format paysage), ajouter la mention `(9:16)`.
4. **Guides magnétiques dynamiques (`snapGuides`) :**
   * Pour chaque ligne dans `snapGuides`, dessiner un trait fin lumineux pleine hauteur (`left: ${g.percent}%`) ou pleine largeur (`top: ${g.percent}%`), couleur `var(--accent)` pour `'center'`/`'edge'`/`'layer'` et `var(--warning)` pour `'third'`.

---

## 5. Composant `PreviewGuidesMenu.svelte`

Affiché dans le groupe droit de `PreviewHeaderBar.svelte` (masqué uniquement si `compactMode === true`).

Props :
```ts
let {
  prefs,
  zoom,
  panActive,
  hasPanOffset,
  onUpdatePrefs,
  onChangeZoom,
  onTogglePan,
  onResetView,
}: {
  prefs: PreviewOverlayPrefs;
  zoom: ViewportZoomValue;
  panActive: boolean;
  hasPanOffset: boolean;
  onUpdatePrefs: (patch: Partial<PreviewOverlayPrefs>) => void;
  onChangeZoom: (zoom: ViewportZoomValue) => void;
  onTogglePan: () => void;
  onResetView: () => void;
} = $props();
```

Contenu :
1. **Bouton Zoom compact (`.stage-combo` avec menu `.stage-dropdown.stage-dropdown-right`) :**
   * Affiche `{formatZoomLabel(zoom)} ▾` (`title="Zoom de l’aperçu (Ctrl + Molette · 0 pour Ajuster)"`).
   * Menu : `Ajuster`, `25 %`, `50 %`, `100 %`, `150 %`, `200 %` + séparateur + bouton `Réinitialiser la vue` (si `zoom !== 'fit' || hasPanOffset`).
2. **Bouton Outil Main / Panoramique (`.icon-btn`, `<Icon name="hand" size={13} />`) :**
   * `class:active={panActive}`, `title="Outil Main : déplacer le viewport (ou Clic molette / Alt+Glisser)"`, `onclick={onTogglePan}`.
3. **Bouton Guides & Aides (`.icon-btn`, `<Icon name="thirds" size={13} />`) :**
   * `class:active={prefs.gridThirds || prefs.safeZones16x9 || prefs.socialMask9x16 !== 'none' || prefs.alphaCheckerboard}`
   * `title="Guides visuels, Safe Zones, gabarits 9:16 et damier alpha"`
   * Ouvre un popover `.stage-dropdown.stage-dropdown-right` (avec `.popover-backdrop` pour fermeture clic extérieur) contenant :
     * Section `GUIDES & REPÈRES` :
       * Bascule `Règle des tiers (3×3)` (`<Icon name="thirds" size={12} />`)
       * Bascule `Zones de sécurité 16:9` (`<Icon name="safeZone" size={12} />`)
       * Bascule `Damier transparence (alpha)` (`<Icon name="checkerboard" size={12} />`)
       * Bascule `Guides magnétiques` (`<Icon name="magnet" size={12} />`)
     * Séparateur + section `ZONES MASQUÉES 9:16` :
       * Boutons radio / items actifs : `Aucun`, `TikTok`, `Instagram Reels`, `YouTube Shorts` (`<Icon name="smartphone" size={12} />`).

---

## 6. Composant `PreviewTransformOverlay.svelte`

Rendu à l'intérieur de `.stage-frame` uniquement quand `interactive === true` (`!compactMode && !isSuspendedByExpanded && !panActive`).

Props :
```ts
let {
  comp,
  fps,
  stageFrameEl,
  boxes,
  selectedBox,
  editingTextClipId,
  onDraftChange,
  onSnapGuidesChange,
  onCommitTransform,
  onStartInlineTextEdit,
  onCommitInlineText,
  onCancelInlineText,
}: { ... } = $props();
```

### 6.1 Sélection directe au clic (Hit-targets transparents)
* Pour chaque `box` dans `boxes` (triés du bas vers le haut, donc les calques supérieurs captent le clic en priorité) :
  * Rendre un `<div class="stage-hit-box">` positionné sur `(box.centerX / comp.width * 100%, box.centerY / comp.height * 100%)` avec taille `(box.width / comp.width * 100%, box.height / comp.height * 100%)` et `transform: translate(-50%, -50%) rotate(${box.rotationDeg}deg)`.
  * **`onpointerdown` (bouton gauche uniquement, sans `Alt`) :**
    * `e.stopPropagation();`
    * Sélectionne immédiatement `studio.selectClip(box.clipId)`.
    * Si `!box.locked`, démarre un suivi de drag de déplacement (seuil `> 3px` avant d'activer le déplacement live pour ne pas déplacer sur un clic simple) :
      * Dès que le drag démarre (`moved === true`), met en pause la lecture si `studio.playing` (`studio.pause()`).
      * Calcule `visualScale = stageFrameEl.getBoundingClientRect().width / Math.max(1, comp.width)`.
      * Convertit `(dxClient, dyClient)` en `(dxComp, dyComp)` (`dxClient / visualScale`, `dyClient / visualScale`).
      * Si `e.shiftKey`, contraint le déplacement sur l'axe dominant (`|dxComp| >= |dyComp|` ? `dyComp = 0` : `dxComp = 0`).
      * Appelle `computeSnappedPosition(...)` avec `enabled: snapGuidesEnabled && !e.ctrlKey && !e.metaKey`.
      * Met à jour `onSnapGuidesChange(snapped.guides)` et `onDraftChange(...)` à 60 fps :
        * Si `box.kind === 'text' || box.kind === 'graphic'` et `!hasPositionKeyframes(comp, box.clipId)` → calcule `xPercent = clamp(0, 100, (snapped.centerX / comp.width) * 100)` et `yPercent = clamp(0, 100, (snapped.centerY / comp.height) * 100)`.
        * Sinon → calcule `posX = Math.round(snapped.centerX - comp.width / 2)` et `posY = Math.round(snapped.centerY - comp.height / 2)` (ou pour texte/graphique avec clés PositionX/Y : `posX = Math.round(snapped.centerX - (box.xPercent / 100) * comp.width)`).
      * Au `pointerup` : si `moved`, appelle `onCommitTransform(draft)` puis nettoie `onSnapGuidesChange([])`.
    * Si `box.locked` et drag > 3px → `app.notify('info', 'Piste verrouillée : déverrouille-la pour déplacer ce calque.')`.
  * **`ondblclick` :**
    * `e.stopPropagation();`
    * Si `box.kind === 'text'` et `!box.locked` → `onStartInlineTextEdit(box.clipId)`.
    * Sinon si `!expandedMode` → `studio.expandedPreviewOpen = true`.

### 6.2 Boîte englobante, 8 poignées d'échelle & poignée de rotation (`selectedBox`)
Lorsque `selectedBox !== null && editingTextClipId !== selectedBox.clipId` :
* Rendre `.stage-transform-box` positionnée exactement sur `selectedBox` (même centre %, largeur %, hauteur %, rotation `rotate(${selectedBox.rotationDeg}deg)`), `class:is-locked={selectedBox.locked}`.
* Afficher un micro-badge de statut au coin supérieur gauche de la boîte :
  * Si `selectedBox.locked` → icône `lock` + `Verrouillé`.
  * Sinon pendant une transformation active → HUD temps réel (`X: 120 · Y: -40` ou `112% × 112%` ou `15°`).
* Si `!selectedBox.locked` :
  * **8 poignées d'échelle** (`nw`, `n`, `ne`, `e`, `se`, `s`, `sw`, `w`) :
    * `onpointerdown` avec `setPointerCapture` + `stopPropagation()`.
    * Pour les coins (`nw`, `ne`, `se`, `sw`), `lockAspect = !e.shiftKey` (ratio verrouillé par défaut comme CapCut/Figma, `Maj` permet la déformation libre — ou inversement : **spec claire :** `lockAspect = e.shiftKey || (selectedBox.kind !== 'graphic')` → **encore plus simple et intuitif :** sur les coins, **ratio uniforme verrouillé par défaut**, et `Alt` ou les poignées latérales `n/s/e/w` pour l'échelle non uniforme ; indiquer dans l'infobulle `"Glisser pour redimensionner"`).
    * Appelle `computeHandleResize(...)` → met à jour `onDraftChange({ clipId, kind, scaleX, scaleY })` à 60 fps.
    * Au `pointerup` → `onCommitTransform(draft)` (envoie `setKeyframes: [ScaleX, ScaleY]` atomiquement).
  * **Tige + Poignée de rotation** au-dessus du bord nord (`.stage-rotate-stem` + `.stage-rotate-handle` avec `<Icon name="rotateCw" size={10} />`) :
    * `onpointerdown` avec `setPointerCapture` + `stopPropagation()`.
    * Calcule le centre écran de la boîte via `boxEl.getBoundingClientRect()`.
    * Appelle `computeRotationDegrees({ ..., snap15: e.shiftKey })` (`title="Glisser pour pivoter (Maj : pas de 15°)"`).
    * Met à jour `onDraftChange({ clipId, kind, rotationDeg })` à 60 fps.
    * Au `pointerup` → `onCommitTransform(draft)` (envoie `setKeyframes: [RotationDegrees]`).
* **Annulation `Escape` pendant un drag actif :**
  * Écouter `keydown` sur `window` uniquement tant qu'un drag (move/resize/rotate) est en cours : `Escape` annule le drag, remet `onDraftChange(null)` et `onSnapGuidesChange([])` sans rien persister.

### 6.3 Édition texte inline (`editingTextClipId`)
Lorsque `editingTextClipId` correspond à un `text_clip` actif :
* Rendre un `<textarea class="stage-inline-text-editor">` superposé exactement sur la position/style du clip texte (auto-focus + `select()` via action `use:focusSelect`, hauteur auto).
* `onpointerdown={(e) => e.stopPropagation()}` et `onclick={(e) => e.stopPropagation()}` pour éviter que le clic dans le texte ne relance la lecture ou ferme l'éditeur.
* `onkeydown` :
  * `Escape` → `e.preventDefault(); e.stopPropagation(); onCancelInlineText();`
  * `(e.ctrlKey || e.metaKey) && e.key === 'Enter'` → `e.preventDefault(); onCommitInlineText(clipId, draftValue);`
* `onblur` → `onCommitInlineText(clipId, draftValue);`

---

## 7. Intégration dans `StudioPreviewStage.svelte` & `PreviewHeaderBar.svelte`

### 7.1 `PreviewHeaderBar.svelte`
* Accepter les nouvelles props optionnelles de L2 (`overlayPrefs`, `zoom`, `panActive`, `hasPanOffset`, `onUpdateOverlayPrefs`, `onChangeZoom`, `onTogglePan`, `onResetView`) et monter `<PreviewGuidesMenu ... />` dans le groupe droit juste avant le sélecteur de qualité et le bouton Snapshot PNG (masqué si `compactMode`).

### 7.2 `StudioPreviewStage.svelte`
1. **États locaux L2 :**
   * `overlayPrefs = $state<PreviewOverlayPrefs>(readPreviewOverlayPrefs());`
   * `viewportZoom = $state<ViewportZoomValue>('fit');`
   * `panX = $state(0); panY = $state(0);`
   * `panToolActive = $state(false);`
   * `isPanning = $state(false);`
   * `liveTransformDraft = $state<LiveTransformDraft | null>(null);`
   * `snapGuides = $state<SnapGuideLine[]>([]);`
   * `editingTextClipId = $state<string | null>(null);`
   * `const interactiveCanvas = $derived(!compactMode && Boolean(comp) && !isSuspendedByExpanded);`
2. **Zoom & Panoramique sur `.stage-viewport` :**
   * Envelopper `.stage-frame` dans `<div class="stage-zoom-surface" style={zoomSurfaceStyle}>` où :
     * Si `viewportZoom === 'fit'`, `transform: translate(${panX}px, ${panY}px)` (et `.stage-frame` occupe 100 % comme avant).
     * Si `typeof viewportZoom === 'number'`, `transform: translate(${panX}px, ${panY}px) scale(${viewportZoom})` avec `transform-origin: center center`.
   * Sur `.stage-viewport` :
     * `onwheel` : si `e.ctrlKey || e.metaKey`, `e.preventDefault()`, ajuste `viewportZoom` (depuis `1` si `'fit'`) par pas de `±0.15`, clampé dans `[0.25, 3.0]`.
     * `onpointerdown` :
       * Si clic molette (`e.button === 1`) OU (`e.button === 0 && (panToolActive || e.altKey)`) : démarre le panoramique (`setPointerCapture`, `panX`/`panY` mis à jour au `onpointermove`, `cursor: grabbing`).
       * Sinon si `e.button === 0 && e.target === e.currentTarget && interactiveCanvas` : clic sur le fond autour du cadre → désélectionne (`studio.selectClip(null)`) et ferme l'édition texte inline si ouverte.
   * Afficher un petit bouton pilule flottant `.stage-view-reset-pill` en bas à droite de `.stage-viewport` dès que `viewportZoom !== 'fit' || Math.abs(panX) > 2 || Math.abs(panY) > 2` (`{formatZoomLabel(viewportZoom)} · Réinitialiser`).
   * Si `studio.activeCompId` change : réinitialiser `editingTextClipId = null`, `liveTransformDraft = null`, `snapGuides = []`.
3. **Damier transparence (Alpha) :**
   * Appliquer `class:alpha-checkerboard={overlayPrefs.alphaCheckerboard && activeBgMode !== 'solid_color' && activeBgMode !== 'solidcolor'}` sur `.stage-frame`.
4. **Application de `liveTransformDraft` à 60 fps :**
   * Dans `layerTransformStyle(layer)` et `overlayKeyframeStyle(...)` : si `liveTransformDraft?.clipId === clipId`, substituer `posX`, `posY`, `scaleX`, `scaleY`, `rotationDeg` par les valeurs du draft.
   * Pour les textes et graphiques : si `liveTransformDraft?.clipId === clipId`, utiliser `liveTransformDraft.xPercent ?? item.x_percent` et `liveTransformDraft.yPercent ?? item.y_percent` pour `left` / `top`.
   * Masquer le texte statique (`visibility: hidden`) pendant que `editingTextClipId === tx.clip_id` pour éviter un double rendu sous le `<textarea>` inline.
5. **Commit atomique des transformations (`handleCommitTransform`) :**
   * Calculer `frame = computeClipCurrentFrame(studio.playheadUs, targetStartUs, fps)`.
   * Si `draft.xPercent !== undefined || draft.yPercent !== undefined` :
     * Pour `text` : `await studio.mutate('studio.composition.update_clip', { clipId, xPercent: round2(draft.xPercent), yPercent: round2(draft.yPercent) });`
     * Pour `graphic` : `await studio.updateClipExtended(clipId, { xPercent: round2(draft.xPercent), yPercent: round2(draft.yPercent) });`
   * Construire `kfUpdates: Array<Record<string, unknown>> = []` pour chaque propriété définie dans le draft (`posX` → `PositionX`, `posY` → `PositionY`, `scaleX` → `ScaleX`, `scaleY` → `ScaleY`, `rotationDeg` → `RotationDegrees`) avec `interpolation: 'Linear'`.
   * Si `kfUpdates.length > 0` : `await studio.updateClipExtended(clipId, { setKeyframes: kfUpdates });`
   * Effacer `liveTransformDraft = null` dans un bloc `finally`.
6. **Calcul des `ClipCanvasBox[]` (`canvasBoxes`) :**
   * Dériver la liste des boîtes pour tous les calques actifs (visuels, graphiques, textes, quiz), en mesurant la taille réelle des overlays texte/graphique via `data-clip-id` DOM rect si disponible (divisé par `visualScale`), et `computeFittedMediaBaseSize(...)` pour les vidéos/images.
7. **Monter les deux overlays dans `.stage-frame` :**
   * `<PreviewGuidesOverlay prefs={overlayPrefs} compWidth={comp.width} compHeight={comp.height} {snapGuides} />`
   * `{#if interactiveCanvas && !panToolActive}` → `<PreviewTransformOverlay ... />`

---

## 8. Styles (`src/styles/studio-preview-l2.css` & `src/styles/studio.css`)

* Ajouter `@import './studio-preview-l2.css';` dans `src/styles/studio.css`.
* Définir dans `studio-preview-l2.css` :
  * `.stage-zoom-surface` (centrage flex, `will-change: transform`)
  * `.stage-viewport.is-pan-ready` (`cursor: grab`), `.stage-viewport.is-panning` (`cursor: grabbing`)
  * `.stage-frame.alpha-checkerboard` (damier CSS `conic-gradient` doux adapté dark/light)
  * `.stage-view-reset-pill` (pilule discrète en bas à droite du viewport)
  * `.stage-dropdown-right` (`left: auto; right: 0;`)
  * `.stage-guides-layer`, `.stage-safe-action`, `.stage-safe-title`, `.stage-safe-label`, `.stage-safe-cross`, `.stage-social-mask-zone`, `.stage-social-badge`, `.stage-snap-line`
  * `.stage-hit-box`, `.stage-transform-box` (bordure `1.5px solid var(--accent)`, `.is-locked` en `var(--warning)`), `.stage-handle` (8 poignées carrées 8×8 px arrondies blanches bordure accent, curseurs `nwse-resize`/`nesw-resize`/`ns-resize`/`ew-resize`), `.stage-rotate-stem`, `.stage-rotate-handle`, `.stage-transform-hud`
  * `.stage-inline-text-editor` (`resize: none`, fond semi-transparent, contour accent net, `z-index: 40`)

---

## 9. Critères d'acceptation & Commandes de vérification obligatoires

Exécuter dans cet ordre exact :
```powershell
cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets
cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops
pnpm --dir native/track-content-desktop/resources/ui-v2 check
pnpm --dir native/track-content-desktop/resources/ui-v2 build
```

Critères bloquants :
- [ ] `cargo check`, `cargo clippy -- -D warnings` et `cargo test studio_timeline_ops` retournent **0 erreur / 0 warning** (incluant le nouveau test `set_keyframes_batch_updates_multiple_properties_atomically`).
- [ ] `pnpm check` retourne **0 erreur** (0 nouveau warning Svelte a11y dans les fichiers créés/modifiés).
- [ ] `pnpm build` réussit et met à jour `native/track-content-desktop/resources/ui-v2/dist/index.html`.
- [ ] Aucun fichier UI v2 créé/modifié ne dépasse **45 Ko** (`StudioPreviewStage.svelte` ≤ 36 Ko).
- [ ] En mode `compactMode` (vue Comparaison), aucune poignée ni boîte de transformation ne gêne la comparaison.
- [ ] `Espace`, `J/K/L`, `M`, `Maj+M`, `←/→`, *Aperçu agrandi*, les 7 entrées du menu *Panneaux* et tous les acquis L1 restent 100 % intacts.

---

## 10. Rapport de retour automatique à écrire (`LOT-L2-REPORT.md`)

À la toute fin, créer `native/track-content-desktop/docs/player-evolution/LOT-L2-REPORT.md` avec ce format exact :

```markdown
# Rapport d'implémentation — Lot L2

- **Statut global :** SUCCES | PARTIEL | ECHEC
- **Date :** YYYY-MM-DD HH:MM

## Fichiers créés
- `chemin` (taille en octets)

## Fichiers modifiés
- `chemin` (taille en octets)

## Checklist des exigences
- [x] 1. studio_timeline_ops.rs (setKeyframes atomique + test unitaire)
- [x] 2. Icon.svelte (6 nouvelles icônes L2)
- [x] 3. previewTransformHelpers.ts (prefs localStorage, snap guides, resize/rotation math, zoom presets)
- [x] 4. PreviewGuidesOverlay.svelte (tiers 3x3, Safe Zones 16:9, masques 9:16 TikTok/Reels/Shorts, snap lines)
- [x] 5. PreviewGuidesMenu.svelte (menu Guides & Aides, sélecteur zoom, outil Main, reset vue)
- [x] 6. PreviewTransformOverlay.svelte (sélection directe, bounding box, 8 poignées, rotation, snap, piste verrouillée, édition texte inline)
- [x] 7. StudioPreviewStage.svelte + PreviewHeaderBar.svelte (zoom/pan, damier alpha, liveTransformDraft 60fps, commit atomique, garde compactMode)
- [x] 8. studio-preview-l2.css + studio.css (thèmes dark/light)

## Vérifications exécutées
### `cargo check` / `cargo clippy` / `cargo test studio_timeline_ops`
(copier le résumé exact / codes retour)

### `pnpm check`
(copier le résumé exact / code retour)

### `pnpm build`
(copier le résumé exact / code retour)

## Notes / Écarts éventuels pour l'Architecte
- (lister tout compromis, doute ou comportement particulier)
```
