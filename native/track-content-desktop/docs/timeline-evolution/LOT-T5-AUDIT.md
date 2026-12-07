# Audit Architecte & Correctifs Chirurgicaux — Lot T5

- **Date :** 2026-12-06
- **Verdict d'audit :** **CORRECTIONS BLOQUANTES REQUISES**
- **Destinataire :** Agent d'implémentation local.

Les Piliers 1 et 2 sur `StudioTimelineStrip.svelte`, `TimelineTracksArea.svelte`, `timelineDrag.ts`, `TimelineChronologiesBar.svelte`, `studio-timeline.css`, `TextAudioTimeline.svelte` et `AudioTimeline.svelte` sont globalement bien posés.
En revanche, l'audit ligne par ligne a révélé **des bugs critiques de compilation TypeScript et d'exécution (crash WebView2)** dans `VisualsTimeline.svelte` et `visualsTimelineHelpers.ts` (qui expliquent les **48 erreurs** de `pnpm check`, alors que `pnpm check` était à **0 erreur** à la fin du Lot T4), ainsi qu'un `StudioChronologiesStrip.svelte` incomplet.

Appliquer **strictement et littéralement** les 5 correctifs ci-dessous, puis obtenir **`pnpm check` = 0 erreur (code 0)** avant de mettre à jour `LOT-T5-REPORT.md`.

---

## Correctif 1 (CRITIQUE — Modèle de données & TypeScript) — `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/visualsTimelineHelpers.ts`

### Problèmes constatés
1. `resolveDefaultTransferTrackId` et `findVoiceTrackAndClips` supposent que `track.clips` existe et que `comp.assets` est un objet dictionnaire (`comp.assets?.[id]`). **C'est faux :** dans `ExtendedComposition`, les clips sont dans `comp.video_clips`, `comp.image_clips`, `comp.text_clips`, `comp.audio_clips`, `comp.graphic_clips`, `comp.quiz_clips` (chacun avec `.track_id`), et `comp.assets` est un **tableau** (`CompositionAsset[]`). Conséquence : la piste `Voix · Waveform` reste toujours vide et `pnpm check` échoue.
2. `candidateMediaPath` lit uniquement `candidate.local_path`, alors que `studio_visuals.rs` sérialise `media_path` et `localPath` -> toutes les vignettes de placements dans `VisualsTimeline.svelte` disparaissent. De plus, `candidate.preview_url` n'existe pas sur `ScriptVisualCandidate`.
3. `ScriptVisualPassage.start_us` et `end_us` sont `number | null` -> des comparaisons directes sans garde provoquent des erreurs TypeScript.
4. `ScriptVisualPlacement.review_state` vaut `'proposed' | 'approved' | 'reserved'` (jamais `'rejected'` ni `'pending'`).

### Remplacement complet de `visualsTimelineHelpers.ts`
Remplacer **l'intégralité** de `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/visualsTimelineHelpers.ts` par :

```typescript
import type { ExtendedComposition } from '../../../lib/studio.svelte';
import type {
  ScriptVisualCandidate,
  ScriptVisualPassage,
  ScriptVisualPlacement,
} from '../../../lib/visualsTypes';

type CompositionTrack = ExtendedComposition['tracks'][number];

const STORAGE_HEIGHT_KEY = 'tc_ui_v2_visuals_tl_height';
const DEFAULT_HEIGHT_PX = 260;

export function candidateMediaPath(candidate: ScriptVisualCandidate | null): string {
  if (!candidate) return '';
  const rec = candidate as unknown as Record<string, unknown>;
  const raw =
    (typeof rec.localPath === 'string' && rec.localPath) ||
    (typeof rec.media_path === 'string' && rec.media_path) ||
    (typeof rec.local_path === 'string' && rec.local_path) ||
    '';
  return raw.trim();
}

export function candidatePreviewUrl(
  candidate: ScriptVisualCandidate | null,
  mediaUrlFn: (p: string) => string,
): string {
  const path = candidateMediaPath(candidate);
  if (path) return mediaUrlFn(path);
  if (
    candidate?.source_url &&
    /\.(png|jpe?g|webp|gif|svg)(\?|$)/i.test(candidate.source_url)
  ) {
    return candidate.source_url;
  }
  return '';
}

export function formatVisualsTimecode(us: number): string {
  const safe = Math.max(0, Math.round(us));
  const totalMs = Math.floor(safe / 1000);
  const ms = totalMs % 1000;
  const totalSec = Math.floor(totalMs / 1000);
  const sec = totalSec % 60;
  const min = Math.floor(totalSec / 60);
  return `${String(min).padStart(2, '0')}:${String(sec).padStart(2, '0')}.${String(ms).padStart(3, '0')}`;
}

export function formatVisualsShortSec(us: number | null | undefined): string {
  if (us === null || us === undefined || !Number.isFinite(us)) return '0.0s';
  return `${(Math.max(0, us) / 1_000_000).toFixed(1)}s`;
}

export function formatVisualsDeltaSec(us: number): string {
  const sec = us / 1_000_000;
  return `${sec >= 0 ? '+' : ''}${sec.toFixed(2)}s`;
}

export function computeVisualsTimelineEndUs(
  passages: ScriptVisualPassage[],
  placements: ScriptVisualPlacement[],
  compDurationUs: number,
): number {
  let maxUs = Math.max(0, compDurationUs || 0);
  for (const p of passages) {
    if (p.end_us !== null && p.end_us > maxUs) maxUs = p.end_us;
  }
  for (const pl of placements) {
    if (pl.review_state !== 'reserved' && pl.end_us > maxUs) maxUs = pl.end_us;
  }
  return Math.max(15_000_000, maxUs + 4_000_000);
}

export function computeVisualsTicks(
  totalSec: number,
  pxPerSec: number,
): Array<{ sec: number; major: boolean; label: string }> {
  const steps = [0.5, 1, 2, 5, 10, 15, 30, 60, 120];
  let step = steps[steps.length - 1];
  for (const s of steps) {
    if (s * pxPerSec >= 72) {
      step = s;
      break;
    }
  }
  const ticks: Array<{ sec: number; major: boolean; label: string }> = [];
  const minorCount = 4;
  const minorStep = step / minorCount;
  const approxTotal = Math.ceil(totalSec / minorStep);
  const useMinor = approxTotal <= 1600 && minorStep * pxPerSec >= 10;
  const inc = useMinor ? minorStep : step;
  const count = Math.ceil(totalSec / inc);
  for (let i = 0; i <= count; i += 1) {
    const sec = Math.round(i * inc * 1000) / 1000;
    const major = !useMinor || i % minorCount === 0;
    const mins = Math.floor(sec / 60);
    const rem = sec - mins * 60;
    const label = major
      ? mins > 0
        ? `${mins}:${rem < 10 ? '0' : ''}${Number.isInteger(rem) ? rem : rem.toFixed(1)}`
        : `${Number.isInteger(rem) ? rem : rem.toFixed(1)}s`
      : '';
    ticks.push({ sec, major, label });
  }
  return ticks;
}

export function snapVisualsUs(
  rawUs: number,
  opts: {
    enabled: boolean;
    pxPerSec: number;
    fps: number;
    playheadUs: number;
    passages: ScriptVisualPassage[];
    placements: ScriptVisualPlacement[];
    ignorePlacementId?: string;
    ignorePassageId?: string;
  },
): { us: number; guideUs: number | null } {
  const fps = Math.max(1, opts.fps || 30);
  const frameUs = 1_000_000 / fps;
  const clamped = Math.max(0, rawUs);
  const aligned = Math.round(clamped / frameUs) * frameUs;
  if (!opts.enabled) {
    return { us: Math.round(aligned), guideUs: null };
  }
  const thresholdUs = (8 / Math.max(2, opts.pxPerSec)) * 1_000_000;
  const targets: number[] = [0, Math.round(opts.playheadUs)];
  for (const p of opts.passages) {
    if (p.passage_id === opts.ignorePassageId) continue;
    if (p.start_us !== null) targets.push(p.start_us);
    if (p.end_us !== null) targets.push(p.end_us);
  }
  for (const pl of opts.placements) {
    if (pl.placement_id === opts.ignorePlacementId || pl.review_state === 'reserved') continue;
    targets.push(pl.start_us, pl.end_us);
  }
  let best = aligned;
  let bestDist = thresholdUs;
  let guideUs: number | null = null;
  for (const t of targets) {
    const d = Math.abs(clamped - t);
    if (d <= bestDist) {
      bestDist = d;
      best = t;
      guideUs = t;
    }
  }
  return { us: Math.round(best), guideUs };
}

export function resolveDefaultTransferTrackId(comp: ExtendedComposition | null): string {
  if (!comp || !comp.tracks.length) return '';
  const hasVisualOnTrack = (tid: string) =>
    comp.video_clips.some((c) => c.track_id === tid) ||
    comp.image_clips.some((c) => c.track_id === tid);
  const hasAudioOnTrack = (tid: string) =>
    comp.audio_clips.some((c) => c.track_id === tid);
  const hasAnyOtherVisual = (tid: string) =>
    comp.text_clips.some((c) => c.track_id === tid) ||
    comp.graphic_clips.some((c) => c.track_id === tid) ||
    comp.quiz_clips.some((c) => c.track_id === tid);

  const visualTrack = comp.tracks.find((t) => !t.locked && hasVisualOnTrack(t.track_id));
  if (visualTrack) return visualTrack.track_id;

  const emptyNonAudio = comp.tracks.find(
    (t) =>
      !t.locked &&
      !hasAudioOnTrack(t.track_id) &&
      !hasAnyOtherVisual(t.track_id) &&
      !/audio|voix|voice|musique/i.test(t.name),
  );
  if (emptyNonAudio) return emptyNonAudio.track_id;

  const nonAudioOnly = comp.tracks.find((t) => !t.locked && !hasAudioOnTrack(t.track_id));
  if (nonAudioOnly) return nonAudioOnly.track_id;

  const unlocked = comp.tracks.find((t) => !t.locked);
  return unlocked?.track_id ?? comp.tracks[0]?.track_id ?? '';
}

export function findVoiceTrackAndClips(comp: ExtendedComposition | null): {
  track: CompositionTrack | null;
  clips: Array<{ clipId: string; startUs: number; durationUs: number; path: string | null; label: string }>;
} {
  if (!comp) return { track: null, clips: [] };
  const disabled = new Set(comp.disabled_clip_ids ?? []);
  const activeAudio = comp.audio_clips.filter((c) => !disabled.has(c.clip_id));
  const preferredClip =
    activeAudio.find((c) => String(c.kind).toLowerCase() === 'voiceover') ?? activeAudio[0];
  if (!preferredClip) {
    const namedTrack = comp.tracks.find((t) => /voice|voix/i.test(t.name)) ?? null;
    return { track: namedTrack, clips: [] };
  }
  const track = comp.tracks.find((t) => t.track_id === preferredClip.track_id) ?? null;
  const clips = activeAudio
    .filter((c) => c.track_id === preferredClip.track_id)
    .map((c) => {
      const asset = comp.assets.find((a) => a.asset_id === c.asset_id);
      return {
        clipId: c.clip_id,
        startUs: c.start_us,
        durationUs: c.duration_us,
        path: asset?.path ?? null,
        label: asset?.name || c.narration_text || 'Voix',
      };
    });
  return { track, clips };
}

export function readStoredVisualsTimelineHeight(): number {
  try {
    const raw = localStorage.getItem(STORAGE_HEIGHT_KEY);
    if (!raw) return DEFAULT_HEIGHT_PX;
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return DEFAULT_HEIGHT_PX;
    return Math.max(190, Math.min(620, Math.round(parsed)));
  } catch {
    return DEFAULT_HEIGHT_PX;
  }
}

export function persistVisualsTimelineHeight(px: number): void {
  try {
    const clamped = Math.max(190, Math.min(620, Math.round(px)));
    localStorage.setItem(STORAGE_HEIGHT_KEY, String(clamped));
  } catch {
    // ignore storage errors
  }
}
```

---

## Correctif 2 (CRITIQUE — Crash runtime & erreurs TS) — `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte`

Appliquer **toutes** les corrections suivantes dans `VisualsTimeline.svelte` :

1. **Importer `getCachedWaveform` et `formatVisualsDeltaSec` :**
   ```ts
   import { buildWaveformPath, getCachedWaveform, requestAudioWaveform } from '../timeline/timelineMediaVisuals';
   ```
   et importer `formatVisualsDeltaSec` depuis `./visualsTimelineHelpers` (remplacer `formatVisualsShortSec` s'il n'est plus utilisé).
2. **Corriger `fps` :**
   Remplacer `const fps = $derived(comp?.fps || 30);` par :
   ```ts
   const fps = $derived(comp && comp.fps_den > 0 ? comp.fps_num / comp.fps_den : 30);
   ```
3. **Corriger le crash `requestAudioWaveform(...).then(...)` :**
   Remplacer tout le bloc `$effect` waveform par :
   ```ts
   $effect(() => {
     for (const vc of voiceInfo.clips) {
       if (!vc.path) continue;
       const cached = getCachedWaveform(vc.path);
       if (cached && !waveformMap[vc.path]) {
         waveformMap = { ...waveformMap, [vc.path]: cached };
       } else if (!cached) {
         requestAudioWaveform(vc.path, bridge.mediaUrl(vc.path), (p, peaks) => {
           waveformMap = { ...waveformMap, [p]: peaks };
         });
       }
     }
   });
   ```
   Et dans le template de la piste `Voix · Waveform`, lire `const peaks = vc.path ? (waveformMap[vc.path] ?? null) : null;`.
4. **Corriger les appels à `computeWheelZoomFactor` et `normalizeWheelDelta` dans `attachWheel` :**
   ```ts
   function attachWheel(node: HTMLDivElement) {
     return attachNonPassiveWheel(node, (e) => {
       if (isZoomWheelGesture(e)) {
         e.preventDefault();
         const factor = computeWheelZoomFactor(e);
         if (factor === 1) return;
         const rect = node.getBoundingClientRect();
         const localX = Math.max(0, e.clientX - rect.left - HEAD_WIDTH);
         const anchorSec = (node.scrollLeft + localX) / pxPerSec;
         const next = Math.max(2, Math.min(240, pxPerSec * factor));
         visuals.setTimelineZoom(next);
         node.scrollLeft = Math.max(0, anchorSec * next - localX);
         syncRulerScroll();
       } else if (e.altKey) {
         e.preventDefault();
         node.scrollLeft = Math.max(0, node.scrollLeft + normalizeWheelDelta(e));
         syncRulerScroll();
       }
     });
   }
   ```
5. **Corriger les `start_us` / `end_us` nullables des passages :**
   * Déclarer `const timedPassages = $derived(passages.filter((p): p is typeof p & { start_us: number; end_us: number } => p.start_us !== null && p.end_us !== null && p.end_us > p.start_us));`.
   * Dans `startPassageDrag`, accepter `p: typeof timedPassages[number]`.
   * Dans `onResearchDrop`, chercher dans `timedPassages` (`timedPassages.find((p) => us >= p.start_us && us <= p.end_us)`).
   * Dans le template de la piste `Script / Passages`, itérer sur `{#each timedPassages as p (p.passage_id)}`.
6. **Corriger `review_state` (`'proposed' | 'approved' | 'reserved'`, JAMAIS `'rejected'` / `'pending'`) :**
   * Badge du placement :
     `{pl.review_state === 'approved' ? 'VALIDÉ' : pl.review_state === 'reserved' ? 'RÉSERVÉ' : 'PROPOSÉ'}`
   * Menu contextuel clic droit (`Mettre en réserve`) :
     `review_state: 'reserved'` (au lieu de `'rejected'`)
   * CSS : renommer `.vt-placement.state-pending` -> `.vt-placement.state-proposed` et `.vt-placement.state-rejected` -> `.vt-placement.state-reserved`.
7. **Corriger le delta signé sur la pilule `.vt-delta` :**
   Remplacer `formatVisualsShortSec(activeDrag.previewStart - activeDrag.origStart)` par `formatVisualsDeltaSec(activeDrag.previewStart - activeDrag.origStart)`.
8. **Corriger les classes couleur des clips du montage actif :**
   Remplacer `class="vt-block tl-clip kind-{c.kind}"` par `class="vt-block tl-clip {c.kind}"` (afin que les couleurs `.tl-clip.video`, `.tl-clip.image`, `.tl-clip.text`, `.tl-clip.audio`, `.tl-clip.graphic`, `.tl-clip.quiz` s'appliquent).
9. **Ajouter le clic sur zone vide de couloir (seek + désélection) et le nettoyage `onpointercancel` / `onblur` sur `<svelte:window>` :**
   * Sur `<svelte:window>`, ajouter `onpointercancel={handleWindowUp}` et `onblur={handleWindowUp}`.
   * Sur les `.vt-lane` de `Visuels · Recherche` et des pistes du montage, ajouter un `onpointerdown` qui, si `!(e.target as HTMLElement).closest('.vt-block')`, appelle `studio.seek(clientXToUs(e.clientX, e.currentTarget as HTMLElement))`, `studio.selectClip(null)` et `visuals.selectedPlacementId = null`.

---

## Correctif 3 (MAJEUR — Complétude du menu Chronologies) — `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/StudioChronologiesStrip.svelte`

Remplacer `StudioChronologiesStrip.svelte` pour inclure **toutes** les actions spécifiées en Section 3.2 de `LOT-T5-SPEC.md` (`Renommer…` + modale, `Dupliquer la chronologie`, `Définir comme chronologie principale` si `index > 0`, `Supprimer la chronologie` si `studio.compositions.length > 1`) :

```svelte
<script lang="ts">
  import TimelineChronologiesBar from './TimelineChronologiesBar.svelte';
  import type { CtxMenuState } from './timelineHelpers';
  import { studio } from '../../../lib/studio.svelte';

  let { summary }: { summary?: string } = $props();

  let ctxMenu = $state<CtxMenuState>(null);
  let renameModal = $state<{ id: string; currentName: string; draft: string } | null>(null);

  function submitRename(): void {
    if (!renameModal) return;
    const trimmed = renameModal.draft.trim();
    const id = renameModal.id;
    renameModal = null;
    if (trimmed) void studio.renameChronology(id, trimmed);
  }
</script>

<svelte:window
  onclick={() => (ctxMenu = null)}
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      ctxMenu = null;
      renameModal = null;
    }
  }}
/>

<TimelineChronologiesBar comp={studio.activeComp} bind:ctxMenu {summary} />

{#if ctxMenu?.kind === 'chrono'}
  {@const chronoId = ctxMenu.compositionId}
  {@const chronoIndex = ctxMenu.index}
  {@const c = studio.compositions.find((x) => x.composition_id === chronoId)}
  {#if c}
    <div
      class="tl-ctx-menu"
      style={`left:${ctxMenu.x}px; top:${ctxMenu.y}px;`}
      role="menu"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <div class="tl-ctx-title">{c.name}</div>
      <button
        type="button"
        class="tl-ctx-item"
        onclick={() => {
          renameModal = { id: c.composition_id, currentName: c.name, draft: c.name };
          ctxMenu = null;
        }}
      >
        Renommer…
      </button>
      <button
        type="button"
        class="tl-ctx-item"
        onclick={() => {
          void studio.duplicateChronology(c.composition_id);
          ctxMenu = null;
        }}
      >
        Dupliquer la chronologie
      </button>
      {#if chronoIndex > 0}
        <button
          type="button"
          class="tl-ctx-item"
          onclick={() => {
            void studio.pinChronology(c.composition_id);
            ctxMenu = null;
          }}
        >
          Définir comme chronologie principale
        </button>
      {/if}
      <div class="tl-ctx-sep"></div>
      <button
        type="button"
        class="tl-ctx-item"
        onclick={() => {
          void studio.createComposition();
          ctxMenu = null;
        }}
      >
        + Nouvelle chronologie
      </button>
      {#if studio.compositions.length > 1}
        <div class="tl-ctx-sep"></div>
        <button
          type="button"
          class="tl-ctx-item danger"
          onclick={() => {
            void studio.deleteComposition(c.composition_id);
            ctxMenu = null;
          }}
        >
          Supprimer la chronologie
        </button>
      {/if}
    </div>
  {/if}
{/if}

{#if renameModal}
  <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
  <div class="modal-scrim" onclick={() => (renameModal = null)}>
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div class="modal-card" style="max-width:360px;" onclick={(e) => e.stopPropagation()}>
      <h2 style="margin:0 0 10px; font-size:14px;">Renommer la chronologie</h2>
      <input
        class="text-input"
        style="width:100%;"
        bind:value={renameModal.draft}
        onkeydown={(e) => {
          if (e.key === 'Enter') submitRename();
        }}
      />
      <div style="display:flex; justify-content:flex-end; gap:8px; margin-top:12px;">
        <button type="button" class="btn sm" onclick={() => (renameModal = null)}>Annuler</button>
        <button type="button" class="btn sm primary" onclick={submitRename}>Enregistrer</button>
      </div>
    </div>
  </div>
{/if}
```

---

## Correctif 4 (Qualité & Nettoyage) — `AudioTimeline.svelte` & `StudioVisualsView.svelte`

1. **`AudioTimeline.svelte` (`startDrag`) :**
   Remplacer `if (!drag || Math.abs(ev.clientX - drag.startX) <= 3) return;` par un drapeau `let dragMoved = false;` initialisé avant `onMove` :
   ```ts
   let dragMoved = false;
   const onMove = (ev: PointerEvent) => {
     if (!drag) return;
     if (!dragMoved && Math.abs(ev.clientX - drag.startX) <= 3) return;
     dragMoved = true;
     ...
   ```
   *(Permet de ramener un clip à son point de départ pendant un drag sans rester bloqué à ±4 px.)*
2. **`StudioVisualsView.svelte` :**
   * Importer `candidateMediaPath` et `candidatePreviewUrl` depuis `./visualsTimelineHelpers` au lieu de les dupliquer localement (passer `(p) => bridge.mediaUrl(p)` à `candidatePreviewUrl`).
   * Supprimer les 7 anciennes règles CSS mortes de l'ancienne timeline statique (`.timeline-toolbar`, `.timeline-toolbar .btn`, `.timeline-rows`, `.timeline-track`, `.timeline-track > span`, `.timeline-strip-scroll`, `.timeline-passage-pill*`, `.timeline-placement*`, `.track-empty`).

---

## Correctif 5 (BLOQUANT — Zéro erreur `pnpm check` & revalidation)

Exécuter **dans l'ordre exact** et ajouter une section `## 4. Revalidation post-audit T5` dans `native/track-content-desktop/docs/timeline-evolution/LOT-T5-REPORT.md` :

```powershell
pnpm --dir native/track-content-desktop/resources/ui-v2 check
pnpm --dir native/track-content-desktop/resources/ui-v2 build
cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
```

**Critère strictement bloquant :**
- `pnpm check` DOIT retourner **code 0 (0 erreur)** — si une erreur TS subsiste dans l'un des fichiers T5 ou ailleurs, l'afficher intégralement et la corriger avant de terminer.
- `pnpm build` : **code 0**, `resources/ui-v2/dist/index.html` régénéré.
- `cargo check` et `cargo clippy --all-targets -- -D warnings` : **code 0 (0 erreur, 0 warning)**.
- Tous les fichiers UI v2 créés/modifiés restent **< 45 Ko**.
