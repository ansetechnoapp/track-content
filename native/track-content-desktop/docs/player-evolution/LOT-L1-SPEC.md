# Spécification d'implémentation — Lot L1 : Fiabilité, Audio, Effets & Transport Pro

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Faire passer le lecteur central de montage (`StudioPreviewStage.svelte`) et le moteur audio Web Audio (`audioEngine.ts`) à un niveau fiable, fidèle et complet, sans régression de parité `egui` ni sur les vues `Audio`, `Texte/Audio` et `Comparaison`.
> **Périmètre :** 100 % frontend UI v2 (`native/track-content-desktop/resources/ui-v2/src/` + rebuild `dist/index.html`). Aucun fichier Rust à modifier dans ce lot.

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewHelpers.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/ExpandedPreviewScrubber.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview.css`

### Fichiers existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/components/Icon.svelte`
2. `native/track-content-desktop/resources/ui-v2/src/lib/audioEngine.ts`
3. `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineShortcuts.ts`
6. `native/track-content-desktop/resources/ui-v2/src/styles/studio.css`

*(Note : les raccourcis clavier d'Aperçu agrandi sont gérés directement dans `ExpandedPreviewScrubber.svelte` en phase capture, ce qui couvre automatiquement `StudioMontageView`, `StudioAudioView` et `StudioTextAudioView` sans modifier ces 3 vues.)*

### Fichier de retour obligatoire à créer à la fin
* `native/track-content-desktop/docs/player-evolution/LOT-L1-REPORT.md`

---

## 1. Icônes vectorielles (`src/components/Icon.svelte`)

Ajouter dans `PATHS` de `Icon.svelte` les 6 entrées suivantes (ne modifier aucune icône existante) :

```ts
repeat: '<polyline points="17 1 21 5 17 9"/><path d="M3 11V9a4 4 0 0 1 4-4h14"/><polyline points="7 23 3 19 7 15"/><path d="M21 13v2a4 4 0 0 1-4 4H3"/>',
camera: '<path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/><circle cx="12" cy="13" r="4"/>',
skipStart: '<polygon points="19 20 9 12 19 4 19 20"/><line x1="5" y1="19" x2="5" y2="5"/>',
skipEnd: '<polygon points="5 4 15 12 5 20 5 4"/><line x1="19" y1="5" x2="19" y2="19"/>',
chevronLeft: '<polyline points="15 18 9 12 15 6"/>',
gauge: '<path d="M12 14l4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>',
```

*(Note : `chevronRight`, `volume`, `volumeOff`, `play`, `pause`, `stop`, `stepBack`, `stepForward`, `fullscreen`, `exitFullscreen`, `expand`, `views`, `close` existent déjà.)*

---

## 2. Moteur Audio Web Audio (`src/lib/audioEngine.ts`)

Conserver la compatibilité ascendante complète avec les appelants existants (`AudioClipPlaybackSpec`, `preload`, `stopAll`, `sync`, `getBusLevel`) et apporter les évolutions suivantes :

### 2.1 Chaîne de mixage Master (Volume, Mute, Dim, Mono, VU-mètre Master)
Dans `ensureContext()` :
* Créer dans cet ordre :
  1. `busAnalysers['voice' | 'music' | 'effects']` (`AnalyserNode`, `fftSize = 256`)
  2. `masterMonoNode` (`GainNode`) : connecté après les 3 `busAnalysers`. Lorsque `monitorMono === true`, configurer `channelCount = 1`, `channelCountMode = 'explicit'`, `channelInterpretation = 'speakers'` ; lorsque `false`, `channelCount = 2`, `channelCountMode = 'max'`.
  3. `masterGainNode` (`GainNode`) : connecté après `masterMonoNode`. Son gain effectif est :
     `effectiveGain = masterMuted ? 0 : masterVolume * (monitorDim ? 0.2512 : 1.0)` (dim = −12 dB).
  4. `masterAnalyser` (`AnalyserNode`, `fftSize = 256`) : connecté entre `masterGainNode` et `ctx.destination`.
* Ajouter les méthodes publiques :
  * `setMasterVolume(volume: number): void` (clamp `0..1`, met à jour `masterGainNode` immédiatement).
  * `setMasterMuted(muted: boolean): void` (met à jour `masterGainNode` immédiatement).
  * `setMonitorDim(dim: boolean): void` (met à jour `masterGainNode` immédiatement).
  * `setMonitorMono(mono: boolean): void` (met à jour `masterMonoNode` immédiatement).
  * `getMasterLevel(): number` (retourne crête normalisée `0..1` depuis `masterAnalyser`, ou `0` si non en lecture — jamais simulé).

### 2.2 Signature de `sync`, anti-saccade (`seekNonce`), anti-race, `playbackRate` et fondus réels
* Étendre la signature (compatible ascendante) :
  ```ts
  async sync(
    playheadUs: number,
    playing: boolean,
    clips: AudioClipPlaybackSpec[],
    playbackRate = 1.0,
    seekNonce = 0,
  ): Promise<void>
  ```
* Ajouter `private syncGeneration = 0`, `private lastFingerprint = ''`, `private lastSeekNonce = -1`.
  * Dans `stopAll()` : incrémenter `this.syncGeneration += 1`, arrêter/déconnecter toutes les `activeSources`, remettre `this.isPlaying = false` et `this.lastFingerprint = ''`.
* Calculer un `fingerprint` déterministe des clips actifs + `playbackRate` :
  * Inclure `playbackRate.toFixed(2)` + pour chaque clip non muet : `id, url, startUs, endUs, sourceStartUs, gainDb, fadeInUs, fadeOutUs, bus`.
* **Condition de replanification sans faux-positifs à 1.5×/2× :**
  * `const seekChanged = seekNonce !== this.lastSeekNonce;`
  * `const jumped = seekChanged || Math.abs(playheadUs - this.lastPlayheadUs) > 400_000 * Math.max(1, playbackRate);`
  * Replanifier uniquement si `!this.isPlaying || jumped || fingerprint !== this.lastFingerprint`.
  * Mettre à jour `this.lastSeekNonce = seekNonce` et `this.lastPlayheadUs = playheadUs`.
* Lors d'une replanification :
  1. Appeler `this.stopAll()`, capturer `const gen = ++this.syncGeneration`, poser `this.isPlaying = true`, `this.lastFingerprint = fingerprint`, `this.lastSeekNonce = seekNonce`.
  2. Précharger en parallèle (`Promise.all`) les buffers de tous les clips non muets dont `clip.endUs > playheadUs`.
  3. **Vérifier `if (gen !== this.syncGeneration || !this.isPlaying) return;` juste après `await Promise.all(...)`** pour éliminer tout chevauchement asynchrone.
  4. Pour chaque clip avec buffer décodé :
     * `const safeRate = Math.max(0.25, Math.min(4.0, playbackRate || 1.0));`
     * `source.playbackRate.setValueAtTime(safeRate, ctx.currentTime);`
     * `const startMediaUs = Math.max(playheadUs, clip.startUs);`
     * `const offsetSec = Math.max(0, (startMediaUs - clip.startUs + (clip.sourceStartUs ?? 0)) / 1_000_000);`
     * Si `offsetSec >= buffer.duration`, ignorer ce clip (`continue`).
     * `const delaySec = Math.max(0, (clip.startUs - playheadUs) / 1_000_000 / safeRate);`
     * `const remainingTimelineSec = Math.max(0.01, (clip.endUs - startMediaUs) / 1_000_000);`
     * `const sourceDurationSec = Math.min(remainingTimelineSec, Math.max(0.01, buffer.duration - offsetSec));`
     * `const realPlayDurationSec = sourceDurationSec / safeRate;`
     * `const startWhen = ctx.currentTime + delaySec;`
     * `const endWhen = startWhen + realPlayDurationSec;`
     * **Appliquer les fondus (`fadeInUs`, `fadeOutUs`) :**
       * `const peakGain = Math.max(0, Math.pow(10, (clip.gainDb ?? 0) / 20));`
       * `const clipDurUs = Math.max(1, clip.endUs - clip.startUs);`
       * `const fadeInUs = Math.min(Math.max(0, clip.fadeInUs ?? 0), clipDurUs);`
       * `const fadeOutUs = Math.min(Math.max(0, clip.fadeOutUs ?? 0), clipDurUs);`
       * `const localStartUs = startMediaUs - clip.startUs;`
       * Si `fadeInUs > 0 && localStartUs < fadeInUs` :
         * `const startRatio = localStartUs / fadeInUs;`
         * `const remainingFadeInSec = (fadeInUs - localStartUs) / 1_000_000 / safeRate;`
         * `gainNode.gain.setValueAtTime(peakGain * startRatio, startWhen);`
         * `gainNode.gain.linearRampToValueAtTime(peakGain, Math.min(endWhen, startWhen + remainingFadeInSec));`
       * Sinon :
         * `gainNode.gain.setValueAtTime(peakGain, startWhen);`
       * Si `fadeOutUs > 0` :
         * `const fadeOutStartLocalUs = clipDurUs - fadeOutUs;`
         * Si `localStartUs >= fadeOutStartLocalUs` :
           * `const ratio = Math.max(0, (clipDurUs - localStartUs) / fadeOutUs);`
           * `gainNode.gain.setValueAtTime(peakGain * ratio, startWhen);`
           * `gainNode.gain.linearRampToValueAtTime(0.0001, endWhen);`
         * Sinon :
           * `const fadeOutStartWhen = startWhen + (fadeOutStartLocalUs - localStartUs) / 1_000_000 / safeRate;`
           * `if (fadeOutStartWhen < endWhen) { gainNode.gain.setValueAtTime(peakGain, fadeOutStartWhen); gainNode.gain.linearRampToValueAtTime(0.0001, endWhen); }`
     * Démarrer `source.start(startWhen, offsetSec, sourceDurationSec)`.

---

## 3. Helpers purs du lecteur (`src/components/studio/preview/previewHelpers.ts`)

Créer ce module avec les exports exacts suivants :

1. **`export type FramingMode = 'fit' | 'fill' | 'blur' | 'solid_color';`**
2. **`export function framingModeForClip(comp: ExtendedComposition | null, clipId: string): FramingMode`**
   * Reprendre exactement la logique de `format_controls.rs` : `canvas_background_modes[clipId] === 'solidcolor' | 'solid_color'` → `'solid_color'`, `fit === 'cover'` → `'fill'`, `background === 'blur'` → `'blur'`, sinon `'fit'`.
3. **`export function fitModeForClip(comp: ExtendedComposition | null, clipId: string): 'contain' | 'cover'`**
   * Retourne `'cover'` si `visual_fit_modes[clipId] ?? video_fit_modes[clipId]` vaut `'cover'` (insensible à la casse), sinon `'contain'`.
4. **`export function isClipTrackLocked(comp: ExtendedComposition | null, clipId: string): boolean`**
   * Trouve le `track_id` du clip (`video_clips`, `image_clips`, `quiz_clips`, `text_clips`, `graphic_clips`, `audio_clips`) et retourne `Boolean(track?.locked)`.
5. **`export function buildAudioPlaybackSpecs(comp: ExtendedComposition | null, resolveUrl: (path: string) => string): AudioClipPlaybackSpec[]`**
   * Itère sur `comp.audio_clips`.
   * Ignore les clips dans `comp.disabled_clip_ids` ou dont la piste (`comp.tracks`) a `muted === true`.
   * Résout `asset.path` via `comp.assets`. Si absent ou `asset.missing`, ignorer.
   * Si `clip.gain <= 0.0001`, `muted: true` ; sinon `gainDb: 20 * Math.log10(clip.gain)`.
   * Mappe `clip.kind.toLowerCase()` : contient `'voice'` / `'voix'` → `'voice'`, contient `'sfx'` / `'effect'` / `'bruit'` → `'effects'`, sinon `'music'`.
   * Retourne `{ id: clip.clip_id, assetId: clip.asset_id, url: resolveUrl(asset.path), startUs: clip.start_us, endUs: clip.start_us + clip.duration_us, sourceStartUs: clip.source_in_us, gainDb, fadeInUs: clip.fade_in_us, fadeOutUs: clip.fade_out_us, muted, bus }`.
6. **`export function computeClipEffectsStyle(comp: ExtendedComposition | null, clipId: string): { filter: string; mixBlendMode: string; vignetteIntensity: number }`**
   * Combine `comp.clip_effects?.[clipId]` (uniquement ceux avec `enabled !== false`) + `comp.clip_visual_variations?.[clipId]?.subtle_look`.
   * Normalise chaque `effect.kind` avec `String(effect.kind).toLowerCase().replace(/[^a-z0-9]/g, '')` et `const k = Math.max(0, Math.min(1, effect.intensity ?? 0.5))` :
     * `blur` / `gaussianblur` → `blur(${(k * 18).toFixed(1)}px)`
     * `brightness` / `exposure` → `brightness(${(1 + (k - 0.5) * 1.2).toFixed(2)})`
     * `contrast` → `contrast(${(1 + (k - 0.5) * 1.2).toFixed(2)})`
     * `saturation` / `saturate` / `colorboost` → `saturate(${(k * 2).toFixed(2)})`
     * `grayscale` / `monochrome` / `blackandwhite` → `grayscale(${k.toFixed(2)})`
     * `sepia` / `warm` / `warmth` / `vintage` → `sepia(${(k * 0.85).toFixed(2)})`
     * `huerotate` / `hue` / `tint` → `hue-rotate(${Math.round((k - 0.5) * 360)}deg)`
     * `invert` → `invert(${k.toFixed(2)})`
     * `shadow` / `dropshadow` → `drop-shadow(0 ${Math.round(4 + k * 12)}px ${Math.round(8 + k * 20)}px rgba(0,0,0,${(0.35 + k * 0.5).toFixed(2)}))`
     * `glow` / `bloom` → `drop-shadow(0 0 ${Math.round(6 + k * 22)}px rgba(34,184,207,${(0.35 + k * 0.55).toFixed(2)}))`
     * `vignette` → accumule `vignetteIntensity = Math.max(vignetteIntensity, k)`.
   * Si `subtle_look === true`, ajouter `'contrast(1.06) saturate(1.08)'`.
   * Mappe `comp.clip_blend_modes?.[clipId]` vers une valeur CSS `mix-blend-mode` valide (`normal`, `multiply`, `screen`, `overlay`, `darken`, `lighten`, `color-dodge`, `color-burn`, `hard-light`, `soft-light`, `difference`, `exclusion`, `hue`, `saturation`, `color`, `luminosity`), défaut `'normal'`.
7. **`export function computeSlowZoomScale(comp: ExtendedComposition | null, clipId: string, localUs: number, durationUs: number): number`**
   * Si `comp?.clip_visual_variations?.[clipId]?.slow_zoom` est vrai et `durationUs > 0`, retourne `1 + 0.08 * Math.max(0, Math.min(1, localUs / durationUs))` ; sinon `1`.
8. **`export function parseTimecodeToUs(raw: string, fps: number): number | null`**
   * Accepte :
     * `#120` ou `120f` → `Math.round((Math.max(0, n) / safeFps) * 1_000_000)`
     * `SS` ou `SS.mmm` → `Math.round(seconds * 1_000_000)`
     * `MM:SS` → `(m * 60 + s) * 1_000_000`
     * `MM:SS.ff` (2 chiffres après `.`) → `((m * 60 + s) + ff / safeFps) * 1_000_000`
     * `MM:SS.mmm` (3 chiffres après `.`) → `((m * 60 + s) * 1_000_000) + mmm * 1000`
     * `HH:MM:SS.mmm` ou `HH:MM:SS:ff`
   * Retourne `null` si format invalide ou `NaN`.
9. **`export function formatTimecodeDisplay(us: number, fps: number, mode: 'timecode' | 'frames'): string`**
   * En mode `'frames'`, retourne `Img ${Math.floor((Math.max(0, us) / 1_000_000) * Math.max(1, fps)) + 1}`.
   * En mode `'timecode'`, si `us >= 3_600_000_000` affiche `HH:MM:SS.ff`, sinon `MM:SS.ff` (compatibilité exacte avec `formatTimecode`).
10. **`export function renderCompositeFrameToPng(opts: CompositeCaptureOptions): string | null`**
    * Dessine dans un `<canvas>` dimensionné selon `previewQuality` (`full`: `Math.min(1920, comp.width)`, `half`: `Math.min(960, Math.round(comp.width / 2))`, `quarter`: `Math.min(480, Math.round(comp.width / 4))`) × hauteur proportionnelle :
      1. Fond (`solid_color` si actif, sinon `#0d0f14`).
      2. Couche `blur` si active (dessiner le calque primaire en `cover` avec `ctx.filter = 'blur(22px) brightness(0.65)'`, puis réinitialiser `ctx.filter = 'none'`).
      3. Chaque calque visuel (`<img>` / `<video>`) trié du bas vers le haut, en respectant : `object-fit` (`contain` vs `cover`), `translate`/`scale`/`flipX`/`rotate` autour du centre, `globalAlpha = opacity`, `ctx.filter`, et `globalCompositeOperation` pour le mode de fusion.
      4. Chaque graphique actif (boîte + libellé), chaque texte actif (boîte, bordure, arrondi, police, gras, alignement, retour ligne multiligne, couleur, ombre portée, transformations images-clés), et chaque carte Quiz active (fond, bordure accent, titre `QUIZ`, question).
      5. Vignette radiale si `vignetteIntensity > 0`.
    * Retourne `canvas.toDataURL('image/png')`.

---

## 4. État et Transport dans `src/lib/studio.svelte.ts`

Ajouter les champs réactifs et méthodes suivants dans `StudioState` (sans casser aucune méthode existante) :

### 4.1 Nouveaux états
```ts
playbackRate = $state<number>(1);
playbackSeekNonce = $state<number>(0);
loopMode = $state<'off' | 'all' | 'work_area'>('off');
masterVolume = $state<number>(readStoredVolume()); // localStorage 'tc_ui_v2_preview_volume', défaut 1.0
monitorMono = $state<boolean>(false);
monitorDim = $state<boolean>(false);
timecodeDisplayMode = $state<'timecode' | 'frames'>('timecode');
previewQuality = $state<'full' | 'half' | 'quarter'>('full');
```
*(Utiliser `montageSoloMuted` déjà présent comme état Muet master du lecteur — `comparison.svelte.ts` le pilote aussi — et le synchroniser avec `audioEngine.setMasterMuted(this.montageSoloMuted)`.)*

### 4.2 Méthodes de contrôle transport & monitoring
* `setPlaybackRate(rate: number): void` — clamp `0.25..4`, met à jour `playbackRate` et incrémente `playbackSeekNonce += 1`.
* `cycleLoopMode(): void` — cycle `'off'` → `'all'` → `'work_area'` (uniquement si `workArea.inUs !== null && workArea.outUs !== null && workArea.outUs > workArea.inUs`, sinon retour `'off'`).
* `setMasterVolume(vol: number): void` — clamp `0..1`, persiste dans `localStorage`, met `montageSoloMuted = false` si `vol > 0 && this.montageSoloMuted`, appelle `audioEngine.setMasterVolume(vol)`.
* `toggleMasterMuted(): void` — inverse `montageSoloMuted` et appelle `audioEngine.setMasterMuted(this.montageSoloMuted)`.
* `toggleMonitorMono(): void` — inverse `monitorMono` et appelle `audioEngine.setMonitorMono(this.monitorMono)`.
* `toggleMonitorDim(): void` — inverse `monitorDim` et appelle `audioEngine.setMonitorDim(this.monitorDim)`.
* `toggleTimecodeDisplayMode(): void` — alterne `'timecode'` / `'frames'`.
* `shuttleForward(): void` (touche `L`) — arrête tout rewind éventuel ; si `!this.playing`, met `playbackRate = 1` et `play()` ; sinon passe `1 → 1.5 → 2` (et incrémente `playbackSeekNonce += 1`).
* `shuttleStop(): void` (touche `K`) — `pause()`, remet `playbackRate = 1` et arrête tout rewind.
* `shuttleReverse(): void` (touche `J`) — arrête la lecture avant (`pause()`), puis lance ou accélère un pas arrière fluide (`−1×` → `−2×`) via `requestAnimationFrame` (décrémente `playheadUs` jusqu'à `0`, puis s'arrête proprement). Arrêter ce rewind dès que `play()`, `pause()`, `stop()`, `seek()` ou `stepFrame()` est appelé.

### 4.3 Correctif de `play()`, `pause()`, `stop()`, `seek()`, `stepFrame()`
* Dans `seek(us)` et `stepFrame(delta)` : arrêter un éventuel `reverseRaf` et incrémenter `this.playbackSeekNonce += 1`.
* Dans `play()` :
  * Annuler tout `reverseRaf` actif.
  * Calculer `const hasWorkLoop = this.loopMode === 'work_area' && this.workArea.inUs !== null && this.workArea.outUs !== null && this.workArea.outUs > this.workArea.inUs;`.
  * `const limit = this.durationUs > 0 ? this.durationUs : 10_000_000;`
  * Si `hasWorkLoop` : si `this.playheadUs < this.workArea.inUs! || this.playheadUs >= this.workArea.outUs!`, positionner `this.playheadUs = this.workArea.inUs!` et `this.playbackSeekNonce += 1`.
  * Sinon si `this.playheadUs >= limit`, positionner `this.playheadUs = 0` et `this.playbackSeekNonce += 1`.
  * À chaque frame `tick(now)` :
    * `const dtMs = Math.min(100, Math.max(0, now - this.playbackLastTs));`
    * `const next = this.playheadUs + dtMs * 1000 * this.playbackRate;`
    * Si `hasWorkLoop && next >= this.workArea.outUs!` → `this.playheadUs = this.workArea.inUs!; this.playbackSeekNonce += 1;` (continue).
    * Sinon si `next >= limit` :
      * Si `this.loopMode === 'all'` → `this.playheadUs = 0; this.playbackSeekNonce += 1;` (continue).
      * Sinon → `this.playheadUs = limit; this.pause(); return;`.
    * Sinon `this.playheadUs = next;`.
* Dans `pause()` : arrêter `playbackRaf` ET `reverseRaf`, et appeler `audioEngine.stopAll()`.

---

## 5. Composants du lecteur central

### 5.1 `PreviewHeaderBar.svelte`
Remplace la section `.stage-head` de `StudioPreviewStage.svelte` (reçoit `compactMode`, `expandedMode`, `rhythmView`, `stageWidthPx`, `onSnapshot`) :
* **Groupe gauche :**
  * Titre (`Aperçu du montage` ou `Lecteur · <nom>`), badge résolution `{comp.width} × {comp.height}`.
  * **Sélecteur Format (`16:9` / `9:16` / `Perso.`) :**
    * Conserve les choix `16:9` et `9:16`.
    * Ajoute une section **Dimensions personnalisées** dans le dropdown : deux `<input type="number" min="360" max="3840" step="2">` (Largeur × Hauteur pré-remplis avec `comp.width` et `comp.height`) + bouton `Appliquer` qui appelle `studio.setAspectRatio('custom', w, h)` et ferme le menu.
  * **Sélecteur Cadrage (`Ajuster`, `Remplir`, `Flou d’arrière-plan`, `Couleur unie`) :**
    * Calculer `anyTargetTrackLocked = framingTargetIds.some((id) => isClipTrackLocked(comp, id))`.
    * Désactiver le bouton si `framingTargetIds.length === 0 || anyTargetTrackLocked`.
    * Si `anyTargetTrackLocked`, afficher l'infobulle exacte de `format_controls.rs` : `"Déverrouille les pistes vidéo ciblées pour modifier le cadrage."`.
    * Conserver le sélecteur couleur `<input type="color">` lorsque `framingScopeClipId && framingMode === 'solid_color'`.
* **Groupe droit :**
  * Bouton `Partager cette sélection` (uniquement si `rhythmView && !expandedMode`).
  * Sélecteur compact de qualité d'aperçu (`100%` / `1/2` / `1/4`) avec icône `gauge` et infobulle `"Qualité d’aperçu (n’affecte pas l’export final)"` (masqué si `compactMode` très étroit).
  * Bouton **Capture d'image PNG** (`<Icon name="camera" size={14} />`, `title="Capturer l’image courante en PNG"`, désactivé si `!comp`) : appelle `onSnapshot()` qui télécharge `snapshot-<comp>-<timecode>.png` et affiche `app.notify('success', 'Capture PNG enregistrée.')`.
  * **NE PAS rendre** le bouton `Agrandir l’aperçu` ici (instance unique dans `PreviewTransportBar.svelte` — fin du doublon).

### 5.2 `PreviewTransportBar.svelte`
Remplace la section `.stage-transport` de `StudioPreviewStage.svelte` (reçoit `expandedMode`, `expandedTimeline`, `compactMode`, `fps`) :
* **Zone gauche (Timecode éditable) :**
  * Clic sur le timecode actif passe en mode édition (`<input class="stage-tc-input mono">`). `Enter` appelle `parseTimecodeToUs(value, fps)` et `studio.seek(us)` (ou toast d'erreur si format invalide) ; `Escape` ou `blur` annule.
  * Petit bouton discret `TC` / `Img` appelle `studio.toggleTimecodeDisplayMode()`.
  * Affiche `/ {formatTimecodeDisplay(studio.durationUs, fps, studio.timecodeDisplayMode)}`.
* **Zone centre (Transport complet) :**
  * `Début` (`skipStart`, `onclick={() => studio.seek(0)}`),
  * `Image précédente` (`stepBack`, `onclick={() => studio.stepFrame(-1)}`),
  * `Lecture / Pause` (`play` / `pause`, `class:active={studio.playing}`),
  * `Image suivante` (`stepForward`, `onclick={() => studio.stepFrame(1)}`),
  * `Arrêter` (`stop`, `onclick={() => studio.stop()}`),
  * Séparateur vertical subtil,
  * **Bouton Boucle** (`repeat` icon) : `class:active={studio.loopMode !== 'off'}`, micro-badge `I/O` si `loopMode === 'work_area'`, infobulle dynamique (`"Boucle désactivée"`, `"Boucle : tout le montage"`, `"Boucle : zone In/Out"`), `onclick={() => studio.cycleLoopMode()}`.
  * **Sélecteur de vitesse** (`0.5×`, `1×`, `1.5×`, `2×`) : bouton pilule compact affichant `{studio.playbackRate}×` (clic cycle `1 → 1.5 → 2 → 0.5 → 1`) avec `class:active={studio.playbackRate !== 1}` et `title="Vitesse de lecture (J / K / L)"`.
* **Zone droite (Audio + Panneaux + Plein écran + Agrandir) :**
  * Bouton **Muet** (`volume` / `volumeOff`, `class:active={studio.montageSoloMuted}`, `title="Couper / activer le son de l’aperçu (Maj+M)"`, `onclick={() => studio.toggleMasterMuted()}`).
  * Slider compact de **Volume** (`width: 56px`, `min="0" max="1" step="0.05"`, masqué sous `@container (max-width: 540px)` ou en `compactMode`).
  * **Mini VU-mètre** (`width: 24px`, `height: 6px`, mis à jour à ~16 Hz uniquement quand `studio.playing` via `audioEngine.getMasterLevel()`, couleur accent → warning > 0.78 → error > 0.94 ; honnête à 0 si aucun flux Web Audio actif).
  * Boutons discrets `M` (**Mono**, `title="Écoute mono"`, `class:active={studio.monitorMono}`) et `Dim` (**−12 dB**, `title="Atténuation d’écoute (−12 dB)"`, `class:active={studio.monitorDim}`) — masqués sous `@container (max-width: 640px)` ou `compactMode`.
  * Menu **Panneaux** existant (uniquement si `!expandedMode && expandedTimeline` — parité 1:1 exacte).
  * Bouton **Plein écran** (`fullscreen` / `exitFullscreen`, si `!expandedMode`).
  * Bouton **Agrandir l'aperçu** (`expand`, si `!expandedMode`, instance unique).

### 5.3 `ExpandedPreviewScrubber.svelte`
Affiché dans `StudioPreviewStage.svelte` uniquement lorsque `expandedMode === true`, juste au-dessus de `PreviewTransportBar.svelte` :
* Barre de progression pleine largeur (hauteur `26px`, piste centrale `5px` arrondie) :
  * Cliquable et glissable (`onpointerdown` + `setPointerCapture` + `onpointermove`) pour déplacer `studio.playheadUs` sur `[0, Math.max(studio.durationUs, 1)]`.
  * Affiche la zone de travail (`studio.workArea.inUs` → `outUs`) en surbrillance `var(--accent-soft)` si définie.
  * Affiche chaque marqueur `comp.timeline_markers` comme un point cliquable (clic → `studio.seek(marker.time_us)`), avec `title="{marker.label} · {formatTimecode(marker.time_us, fps)}"`.
  * Affiche une infobulle flottante du timecode sous le curseur au survol.
* **Gestion clavier autonome en phase capture (évite tout doublon avec la timeline en arrière-plan dans Montage, Audio et Texte/Audio) :**
  * Dans un `$effect` monté tant que `ExpandedPreviewScrubber` est actif, attacher `window.addEventListener('keydown', onKeydown, true)` (et retirer dans le cleanup).
  * Ignorer si `target` est `INPUT` / `TEXTAREA` / `SELECT` / `isContentEditable`.
  * Intercepter (avec `event.preventDefault(); event.stopPropagation();`) :
    * `Escape` → `studio.expandedPreviewOpen = false`.
    * `Space` → `studio.togglePlay()`.
    * `ArrowLeft` / `ArrowRight` → `stepFrame(±1)` (avec `Shift` : `seek(playheadUs ± 1_000_000)`).
    * `Home` / `End` → `seek(0)` / `seek(studio.durationUs)`.
    * `j` / `k` / `l` (sans Ctrl/Alt/Shift) → `shuttleReverse()` / `shuttleStop()` / `shuttleForward()`.
    * `Shift+M` → `toggleMasterMuted()`.

### 5.4 `StudioPreviewStage.svelte` (Canevas, Synchronisation A/V & États)
1. **Suspension propre du lecteur d'arrière-plan :**
   * `const isSuspendedByExpanded = $derived(!expandedMode && studio.expandedPreviewOpen);`
   * Si `isSuspendedByExpanded === true` :
     * Mettre en pause tous les `<video>` de cette instance (principaux + fond flouté).
     * NE PAS appeler `audioEngine.sync(...)`.
     * NE PAS enregistrer `studio.registerPreviewCapture(...)`.
2. **Synchronisation AudioEngine :**
   * Dans un `$effect` dédié (actif uniquement quand `!isSuspendedByExpanded`) :
     * Appliquer `audioEngine.setMasterVolume(studio.masterVolume)`, `setMasterMuted(studio.montageSoloMuted)`, `setMonitorMono(studio.monitorMono)`, `setMonitorDim(studio.monitorDim)`.
     * Construire `specs = buildAudioPlaybackSpecs(comp, (p) => bridge.mediaUrl(p))`.
     * Appeler `void audioEngine.sync(studio.playheadUs, studio.playing, specs, studio.playbackRate, studio.playbackSeekNonce)`.
   * Nettoyage au démontage : si `!isSuspendedByExpanded`, appeler `audioEngine.stopAll()`.
3. **Synchronisation `<video>` améliorée :**
   * Pour chaque calque vidéo actif (et sa éventuelle copie floutée d'arrière-plan `blurVideoEl`) :
     * `const clipRate = comp?.video_playback_rates?.[layer.clipId] ?? 1.0;`
     * `el.playbackRate = Math.max(0.25, Math.min(4.0, clipRate * studio.playbackRate));`
     * Calculer l'audio source du `<video>` :
       * `const trackMuted = Boolean(comp?.tracks.find((tr) => tr.track_id === layer.trackId)?.muted);`
       * `const clipAudioMuted = Boolean(comp?.source_audio_muted_clip_ids?.includes(layer.clipId)) || Boolean(comp?.clip_visual_variations?.[layer.clipId]?.mute_source_audio);`
       * `el.muted = studio.montageSoloMuted || trackMuted || clipAudioMuted;`
       * `el.volume = Math.max(0, Math.min(1, studio.masterVolume * (studio.monitorDim ? 0.2512 : 1.0)));`
     * **Seuil de resynchro serré sans saturation au scrub :**
       * `const drift = Math.abs(el.currentTime - targetSec);`
       * `const threshold = isPlaying ? 0.12 : 0.03;`
       * Ne recaler que si `drift > threshold && !el.seeking && el.readyState >= 1`.
     * Sur `onloadedmetadata` du `<video>`, appliquer immédiatement `el.currentTime = targetSec` (et lancer `play()` si `studio.playing && !isSuspendedByExpanded`).
4. **Flou d'arrière-plan sur Vidéo ET Image :**
   * Si `primaryVisual && activeBgMode === 'blur'` :
     * Si `primaryVisual.kind === 'image'` → `<img class="stage-layer-blur-bg" ... />`.
     * Si `primaryVisual.kind === 'video'` → `<video bind:this={blurVideoEl} class="stage-layer-blur-bg" muted playsinline preload="auto" crossorigin="anonymous" src={bridge.mediaUrl(primaryVisual.path)} ... />` synchronisé sur le même `targetSec` / `playing` / `playbackRate` que la vidéo principale.
5. **Rendu par calque (cadrage, effets, blend mode, slow zoom, vignette) :**
   * Utiliser `fitModeForClip(comp, layer.clipId)` par calque (et non plus uniquement `activeFitMode` global).
   * Appliquer `computeClipEffectsStyle(comp, layer.clipId)` (`filter` + `mix-blend-mode`) et `computeSlowZoomScale(comp, layer.clipId, localUs, layer.durationUs)` dans `layerTransformStyle(layer)` et `overlayKeyframeStyle(...)`.
   * Si au moins un calque actif a `vignetteIntensity > 0`, afficher `<div class="stage-vignette-overlay" style="opacity:{maxVignette}"></div>` au-dessus des calques visuels (`pointer-events: none`).
   * Afficher un discret badge `1/2` ou `1/4` (`.stage-quality-badge`) dans le coin supérieur gauche du cadre lorsque `studio.previewQuality !== 'full'`.
6. **Indicateurs de chargement et d'erreur média :**
   * Suivre `loadingClips: Record<string, boolean>` et `errorClips: Record<string, string>` sur les `<img>` (`onload`, `onerror`) et `<video>` (`onloadstart`, `onwaiting`, `oncanplay`, `onerror`).
   * Réinitialiser ces maps quand `comp?.composition_id` change ou quand les `clipId` sortent de `activeVisualLayers`.
   * Afficher :
     * Un pill discret en haut à gauche du cadre si un calque actif est en chargement (`Chargement…`).
     * Un bandeau d'erreur lisible en bas du cadre (`role="alert"`) listant le média en erreur (`Média introuvable ou illisible : <nom>`).
7. **Interactions de base sur le canevas :**
   * Clic sur `.stage-frame` → `studio.togglePlay()`.
   * Double-clic sur `.stage-frame` (si `!expandedMode`) → `studio.expandedPreviewOpen = true`.
8. **Capture PNG composite :**
   * `captureFramePngBase64()` délègue à `renderCompositeFrameToPng(...)` afin que les captures (Copilote, Comparaison et bouton Snapshot PNG) incluent les textes, graphiques, quiz, effets, fond flouté et transformations.

---

## 6. Raccourcis clavier (`src/components/studio/timeline/timelineShortcuts.ts`)

Étendre `TimelineShortcutHost` et `handleTimelineKeyDown` sans modifier aucun raccourci existant :
* Ajouter à `TimelineShortcutHost` :
  * `readonly durationUs: number;`
  * `readonly expandedPreviewOpen?: boolean;`
  * `shuttleReverse(): void;`
  * `shuttleStop(): void;`
  * `shuttleForward(): void;`
  * `toggleMasterMuted(): void;`
* Au tout début de `handleTimelineKeyDown` (après le check `INPUT/TEXTAREA/SELECT`) :
  * `if (studio.expandedPreviewOpen) return;` (garantit zéro doublon quand *Aperçu agrandi* gère déjà le clavier).
* Ajouter dans `handleTimelineKeyDown` :
  * `Shift + ArrowLeft` (`!ctrl`) → `studio.seek(Math.max(0, studio.playheadUs - 1_000_000))` (AVANT le check `ArrowLeft` simple !).
  * `Shift + ArrowRight` (`!ctrl`) → `studio.seek(studio.playheadUs + 1_000_000)` (AVANT le check `ArrowRight` simple !).
  * `Home` (`!ctrl && !alt`) → `studio.seek(0)`.
  * `End` (`!ctrl && !alt`) → `studio.seek(studio.durationUs)`.
  * `j` (`!ctrl && !alt && !shift`) → `studio.shuttleReverse()`.
  * `k` (`!ctrl && !alt && !shift`) → `studio.shuttleStop()`.
  * `l` (`!ctrl && !alt && !shift`) → `studio.shuttleForward()`.
  * `Shift + m` (`!ctrl && !alt`) → `studio.toggleMasterMuted()` (AVANT le check `m` simple qui reste `studio.addMarkerAtPlayhead()` !).

---

## 7. Styles (`src/styles/studio-preview.css` & `src/styles/studio.css`)

* Importer `'./studio-preview.css'` dans `src/styles/studio.css`.
* Mettre dans `studio-preview.css` tous les nouveaux styles :
  * `.stage-tc-btn`, `.stage-tc-input`, `.stage-tc-mode-btn`
  * `.stage-speed-btn`, `.stage-loop-badge`, `.stage-vol-slider`, `.stage-vu-meter`, `.stage-vu-fill`, `.stage-mon-pill`
  * `.stage-custom-format-row` (grille propre 2 champs + bouton Appliquer dans le menu Format)
  * `.stage-loading-pill`, `.stage-error-banner`, `.stage-quality-badge`, `.stage-vignette-overlay`
  * `.exp-scrubber`, `.exp-scrubber-track`, `.exp-scrubber-fill`, `.exp-scrubber-workarea`, `.exp-scrubber-marker`, `.exp-scrubber-thumb`, `.exp-scrubber-tip`
* Utiliser `container-type: inline-size` sur `.stage-transport` pour compacter proprement les contrôles audio secondaires sous `560px` sans jamais faire déborder la barre (y compris dans `StudioComparisonView` où `compactMode={true}`).
* Vérifier la compatibilité en `[data-theme="dark"]` ET `[data-theme="light"]`.

---

## 8. Critères d'acceptation & Commandes de vérification obligatoires

Exécuter dans cet ordre exact :
```powershell
pnpm --dir native/track-content-desktop/resources/ui-v2 check
pnpm --dir native/track-content-desktop/resources/ui-v2 build
```

Critères bloquants :
- [ ] `pnpm check` retourne **0 erreur** (et 0 nouveau warning Svelte a11y dans les fichiers créés/modifiés).
- [ ] `pnpm build` réussit et met à jour `native/track-content-desktop/resources/ui-v2/dist/index.html`.
- [ ] Aucun fichier créé/modifié ne dépasse 45 Ko (`StudioPreviewStage.svelte` doit même être plus léger qu'avant).
- [ ] Aucune double lecture audio et aucun double déclenchement clavier quand *Aperçu agrandi* est ouvert (Montage, Audio, Texte/Audio).
- [ ] Aucun doublon du bouton *Agrandir l'aperçu*.
- [ ] Les raccourcis existants (`M` marqueur, `Espace`, `←/→`, `A/B/Q/W/P/N/S`, `I/O/X/D`, `Ctrl+B/Z/Y`) restent 100 % intacts.

---

## 9. Rapport de retour automatique à écrire (`LOT-L1-REPORT.md`)

À la toute fin, créer `native/track-content-desktop/docs/player-evolution/LOT-L1-REPORT.md` avec ce format exact :

```markdown
# Rapport d'implémentation — Lot L1

- **Statut global :** SUCCES | PARTIEL | ECHEC
- **Date :** YYYY-MM-DD HH:MM

## Fichiers créés
- `chemin` (taille en octets)

## Fichiers modifiés
- `chemin` (taille en octets)

## Checklist des exigences
- [x] 1. Icon.svelte (6 nouvelles icônes)
- [x] 2. audioEngine.ts (master volume/mute/mono/dim, VU-mètre, playbackRate, seekNonce anti-saccade, fondus, anti-race)
- [x] 3. previewHelpers.ts (effets, blend modes, slow zoom, cadrage/verrou, timecode parser, capture composite)
- [x] 4. studio.svelte.ts (playbackRate, playbackSeekNonce, loopMode, volume/mono/dim, J/K/L, play/pause corrigés)
- [x] 5. PreviewHeaderBar.svelte (format Perso., garde piste verrouillée, qualité, Snapshot PNG, fin doublon Agrandir)
- [x] 6. PreviewTransportBar.svelte (timecode éditable, boucle, vitesse, audio/VU/mono/dim)
- [x] 7. ExpandedPreviewScrubber.svelte + raccourcis capture modale Aperçu agrandi
- [x] 8. StudioPreviewStage.svelte (audio sync, suspension arrière-plan, flou vidéo, effets/fusion, chargement/erreurs)
- [x] 9. timelineShortcuts.ts (garde expandedPreviewOpen, J/K/L, Home/End, Shift+←/→, Shift+M)
- [x] 10. studio-preview.css + thèmes dark/light

## Vérifications exécutées
### `pnpm check`
(copier le résumé exact / code retour)

### `pnpm build`
(copier le résumé exact / code retour)

## Notes / Écarts éventuels pour l'Architecte
- (lister tout compromis, doute ou comportement particulier)
```
