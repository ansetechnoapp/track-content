<script lang="ts">
  import { onMount } from 'svelte';
  import { app } from '../../../lib/state.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { bridge, rpc } from '../../../lib/ipc';
  import { studioX6 } from '../../../lib/studio/studioX6.svelte';
  import { frameReview } from '../../../lib/frameReviewStore.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { workspaceHub } from '../../../lib/workspaceHub.svelte';
  import {
    THUMBNAIL_PRESETS,
    applyThumbnailPreset,
    createDefaultThumbnailState,
    renderThumbnailToCanvas,
    type ThumbnailComposerState,
    type ThumbnailPresetId,
  } from './thumbnailComposerHelpers';
  import FrameReviewFeedSimulatorModal from './FrameReviewFeedSimulatorModal.svelte';

  interface PackagingFinding {
    code: string;
    severity: string;
    message: string;
    suggestion: string;
  }
  interface PackagingAuditReport {
    ok: boolean;
    packagingScore: number;
    verdict: string;
    blockerCount: number;
    warningCount: number;
    findings: PackagingFinding[];
  }

  let {
    sourceImageUrl = null,
    sourceLocalPath = null,
    sourceLabel = '',
    onClose,
  }: {
    sourceImageUrl?: string | null;
    sourceLocalPath?: string | null;
    sourceLabel?: string;
    onClose: () => void;
  } = $props();

  let config = $state<ThumbnailComposerState>(createDefaultThumbnailState());
  let showYoutubeGuide = $state(true);
  let capturedDataUrl = $state<string | null>(null);
  let loadedImage = $state<HTMLImageElement | null>(null);
  let previewCanvas = $state<HTMLCanvasElement | null>(null);
  let capturingStage = $state(false);

  const effectiveSourceUrl = $derived(capturedDataUrl ?? sourceImageUrl ?? null);
  const activeWorld = $derived(
    config.worldId
      ? (motionWorkspace.worldCatalog.find((w) => w.world_id === config.worldId)?.config ??
          studio.activeComp?.stage_world ??
          null)
      : null,
  );

  let cutoutImage = $state<HTMLImageElement | null>(null);
  let cutoutBackend = $state<string | null>(null);

  let feedOpen = $state(false);
  let feedDataUrl = $state<string | null>(null);
  let auditBusy = $state(false);
  let auditReport = $state<PackagingAuditReport | null>(null);
  let auditError = $state<string | null>(null);
  const feedDurationLabel = $derived.by(() => {
    const sec = Math.round(studio.durationUs / 1_000_000);
    return `${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, '0')}`;
  });

  function openFeedSimulator(): void {
    feedDataUrl = previewCanvas?.toDataURL('image/png') ?? null;
    feedOpen = true;
  }

  async function runPackagingAudit(): Promise<void> {
    auditBusy = true;
    auditError = null;
    try {
      auditReport = await rpc<PackagingAuditReport>('studio.packaging.audit', {
        projectId: frameReview.projectId,
        channelId: workspaceHub.activeChannel?.channelId,
        title: app.activeProject.title,
        thumbnailHeadline: config.headline.trim(),
        badge: config.badge.trim(),
      });
    } catch (err) {
      auditReport = null;
      auditError = err instanceof Error ? err.message : String(err);
    } finally {
      auditBusy = false;
    }
  }

  onMount(() => {
    void motionWorkspace.loadStageWorldCatalog();
    const comp = studio.activeComp;
    if (comp) {
      if (comp.stage_world?.world_id) {
        config.worldId = comp.stage_world.world_id;
        config.vignette = comp.stage_world.vignette;
      }
      const firstLight = comp.stage_lights?.[0];
      if (firstLight) {
        config.lightColor = firstLight.color_hex;
        config.lightIntensity = Math.min(1.5, firstLight.intensity);
        config.lightRadius = firstLight.radius_percent;
        const firstKey = firstLight.keyframes?.[0];
        if (firstKey) {
          config.lightX = Math.max(0, Math.min(100, firstKey.x_percent));
          config.lightY = Math.max(0, Math.min(100, firstKey.y_percent));
        }
      }
      const firstText = comp.text_clips?.[0]?.text?.trim();
      if (firstText) {
        config.headline = firstText.slice(0, 64);
      }
    }
  });

  $effect(() => {
    const url = effectiveSourceUrl;
    if (!url) {
      loadedImage = null;
      return;
    }
    let cancelled = false;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (!cancelled) loadedImage = img;
    };
    img.onerror = () => {
      if (!cancelled) loadedImage = null;
    };
    img.src = url;
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    if (!previewCanvas) return;
    const ctx = previewCanvas.getContext('2d');
    if (!ctx) return;
    const snapshot: ThumbnailComposerState = { ...config };
    renderThumbnailToCanvas(ctx, loadedImage, snapshot, activeWorld, showYoutubeGuide, cutoutImage);
  });

  function selectPreset(id: Exclude<ThumbnailPresetId, 'custom'>): void {
    config = applyThumbnailPreset(config, id);
  }

  function markCustom(): void {
    if (config.preset !== 'custom') {
      config.preset = 'custom';
    }
  }

  async function captureActiveMontage(): Promise<void> {
    capturingStage = true;
    try {
      const dataUrl = await studio.capturePreviewPng();
      if (dataUrl) {
        capturedDataUrl = dataUrl;
        app.notify('success', 'Frame capturée depuis le montage actif.');
      } else {
        app.notify('info', 'Ouvre le lecteur dans Montage vidéo ou Plateau pour capturer le montage.');
      }
    } finally {
      capturingStage = false;
    }
  }

  async function handleExport(): Promise<void> {
    const offscreen = document.createElement('canvas');
    offscreen.width = 1280;
    offscreen.height = 720;
    const ctx = offscreen.getContext('2d');
    if (!ctx) return;
    renderThumbnailToCanvas(ctx, loadedImage, { ...config }, activeWorld, false, cutoutImage);
    const mime = config.format === 'jpg' ? 'image/jpeg' : 'image/png';
    const dataUrl = offscreen.toDataURL(mime, 0.92);
    await frameReview.exportThumbnail({
      imageDataBase64: dataUrl,
      outputName: config.outputName.trim() || 'thumbnail-youtube',
      format: config.format,
      width: 1280,
      height: 720,
      preset: config.preset,
      worldId: config.worldId,
      backgroundBlurPx: config.backgroundBlurPx,
      contrast: config.contrast,
      saturation: config.saturation,
      vignette: config.vignette,
      lightColorHex: config.lightColor,
      lightXPercent: config.lightX,
      lightYPercent: config.lightY,
      lightIntensity: config.lightIntensity,
      lightRadiusPercent: config.lightRadius,
      headline: config.headline.trim() || null,
      badge: config.badge.trim() || null,
      accentColorHex: config.accentColor,
    });
  }
</script>

<div class="thumb-composer-root">
  <section class="thumb-canvas-pane">
    <div class="thumb-toolbar">
      <strong>MINIATURE 1280×720</strong>
      {#if sourceLabel || capturedDataUrl}
        <span class="thumb-source-pill" title={capturedDataUrl ? 'Capture du montage actif' : sourceLabel}>
          {capturedDataUrl ? 'Montage actif' : sourceLabel}
        </span>
      {/if}
      <div class="thumb-toolbar-actions">
        <label class="thumb-guide-check" title="Afficher la zone de durée YouTube (masquée à l'export)">
          <input type="checkbox" bind:checked={showYoutubeGuide} />
          <span>Repère YouTube</span>
        </label>
        <button
          type="button"
          class="btn sm"
          title="Capturer la frame courante du montage actif"
          disabled={capturingStage}
          onclick={() => void captureActiveMontage()}
        >
          {capturingStage ? 'Capture…' : 'Capturer montage'}
        </button>
        <button
          type="button"
          class="btn sm"
          title="Voir la miniature dans un flux YouTube simulé (mobile, accueil, suggestions)"
          disabled={!previewCanvas}
          onclick={openFeedSimulator}
        >
          Aperçu Feed
        </button>
        <button
          type="button"
          class="btn sm"
          title="Auditer titre, texte de miniature et badge contre la niche"
          disabled={auditBusy}
          onclick={() => void runPackagingAudit()}
        >
          {auditBusy ? 'Audit…' : 'Audit Packaging'}
        </button>
        {#if capturedDataUrl}
          <button
            type="button"
            class="btn sm"
            onclick={() => (capturedDataUrl = null)}
          >
            Source
          </button>
        {/if}
        <button type="button" class="btn sm" title="Retour à la révision des frames" onclick={onClose}>
          Retour
        </button>
      </div>
    </div>

    <div class="thumb-stage-wrap">
      <canvas
        bind:this={previewCanvas}
        class="thumb-canvas"
        width="1280"
        height="720"
        aria-label="Aperçu miniature YouTube 1280 par 720"
      ></canvas>
    </div>

    {#if auditReport || auditError}
      <div
        class="thumb-audit-strip"
        class:is-ok={auditReport?.ok === true}
        class:is-blocked={(auditReport?.blockerCount ?? 0) > 0}
        role="status"
      >
        {#if auditError}
          <span>Audit indisponible : {auditError}</span>
        {:else if auditReport}
          <strong>Score {auditReport.packagingScore}/100 · {auditReport.verdict}</strong>
          {#if auditReport.findings.length > 0}
            <ul class="thumb-audit-list">
              {#each auditReport.findings.slice(0, 3) as finding (finding.code)}
                <li title={finding.suggestion}>{finding.message}</li>
              {/each}
            </ul>
          {:else}
            <span>Aucun blocage ni avertissement.</span>
          {/if}
        {/if}
        <button
          type="button"
          class="btn sm"
          onclick={() => {
            auditReport = null;
            auditError = null;
          }}
        >
          Masquer
        </button>
      </div>
    {/if}

    {#if frameReview.lastThumbnailExport}
      {@const exp = frameReview.lastThumbnailExport}
      <div class="thumb-export-banner">
        <div class="thumb-export-meta">
          <strong>Dernier export ({exp.width}×{exp.height} · {exp.format.toUpperCase()} · {(exp.file_size_bytes / 1024).toFixed(1)} Ko)</strong>
          <span class="mono">{exp.output_path}</span>
        </div>
        <button
          type="button"
          class="btn sm"
          onclick={() => app.copyText(exp.output_path, 'Chemin de la miniature copié.')}
        >
          Copier chemin
        </button>
      </div>
    {/if}
  </section>

  <aside class="thumb-controls-pane" aria-label="Réglages miniature YouTube">
    <div class="thumb-card">
      <div class="thumb-card-title">Presets 1-clic</div>
      <div class="thumb-preset-grid">
        {#each THUMBNAIL_PRESETS as preset (preset.id)}
          <button
            type="button"
            class="thumb-chip"
            class:is-active={config.preset === preset.id}
            onclick={() => selectPreset(preset.id)}
          >
            {preset.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="thumb-card">
      <div class="thumb-card-title">Titre choc &amp; Badge</div>
      <label class="thumb-field">
        <span>Titre choc</span>
        <textarea
          class="text-input"
          rows="2"
          maxlength="120"
          bind:value={config.headline}
          placeholder="Ex. LE SECRET CACHÉ…"
        ></textarea>
      </label>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Taille ({config.headlineSizePx} px)</span>
          <input type="range" min="48" max="140" step="2" bind:value={config.headlineSizePx} />
        </label>
        <label class="thumb-field">
          <span>Position Y ({config.headlineYPercent}%)</span>
          <input type="range" min="20" max="88" step="1" bind:value={config.headlineYPercent} />
        </label>
      </div>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Inclinaison ({config.headlineTiltDeg.toFixed(1)}°)</span>
          <input type="range" min="-10" max="10" step="0.5" bind:value={config.headlineTiltDeg} oninput={markCustom} />
        </label>
        <label class="thumb-check-row">
          <input type="checkbox" bind:checked={config.highlightBox} onchange={markCustom} />
          <span>Surlignage fond</span>
        </label>
      </div>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Couleur titre</span>
          <input type="color" bind:value={config.headlineColor} oninput={markCustom} />
        </label>
        <label class="thumb-field">
          <span>Couleur accent</span>
          <input type="color" bind:value={config.accentColor} oninput={markCustom} />
        </label>
      </div>
      <label class="thumb-field">
        <span>Badge (haut gauche)</span>
        <input class="text-input" type="text" maxlength="40" bind:value={config.badge} placeholder="Ex. ENQUÊTE, NOUVEAU…" />
      </label>
    </div>

    <div class="thumb-card">
      <div class="thumb-card-title">Ambiance (World) &amp; Optique</div>
      <label class="thumb-field">
        <span>Ambiance Plateau</span>
        <select
          class="text-select"
          value={config.worldId ?? ''}
          onchange={(e) => {
            const val = (e.currentTarget as HTMLSelectElement).value;
            config.worldId = val || null;
            markCustom();
          }}
        >
          <option value="">Aucune ambiance</option>
          {#each motionWorkspace.worldCatalog as w (w.world_id)}
            <option value={w.world_id}>{w.title}</option>
          {/each}
        </select>
      </label>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Flou fond ({config.backgroundBlurPx.toFixed(1)} px)</span>
          <input type="range" min="0" max="16" step="0.5" bind:value={config.backgroundBlurPx} oninput={markCustom} />
        </label>
        <label class="thumb-field">
          <span>Vignettage ({Math.round(config.vignette * 100)}%)</span>
          <input type="range" min="0" max="1" step="0.02" bind:value={config.vignette} oninput={markCustom} />
        </label>
      </div>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Contraste ({config.contrast.toFixed(2)})</span>
          <input type="range" min="0.6" max="1.8" step="0.02" bind:value={config.contrast} oninput={markCustom} />
        </label>
        <label class="thumb-field">
          <span>Saturation ({config.saturation.toFixed(2)})</span>
          <input type="range" min="0" max="1.8" step="0.02" bind:value={config.saturation} oninput={markCustom} />
        </label>
      </div>
    </div>

    <div class="thumb-card">
      <div class="thumb-card-title">Lumière d’accent</div>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Couleur</span>
          <input type="color" bind:value={config.lightColor} oninput={markCustom} />
        </label>
        <label class="thumb-field">
          <span>Intensité ({Math.round(config.lightIntensity * 100)}%)</span>
          <input type="range" min="0" max="1.5" step="0.02" bind:value={config.lightIntensity} oninput={markCustom} />
        </label>
      </div>
      <div class="thumb-two-col">
        <label class="thumb-field">
          <span>Position X ({Math.round(config.lightX)}%)</span>
          <input type="range" min="0" max="100" step="1" bind:value={config.lightX} oninput={markCustom} />
        </label>
        <label class="thumb-field">
          <span>Position Y ({Math.round(config.lightY)}%)</span>
          <input type="range" min="0" max="100" step="1" bind:value={config.lightY} oninput={markCustom} />
        </label>
      </div>
    </div>

    <div class="thumb-card">
      <div class="thumb-card-title">Export fichier</div>
      <div class="thumb-export-row">
        <input
          class="text-input"
          type="text"
          maxlength="64"
          bind:value={config.outputName}
          placeholder="thumbnail-youtube"
          aria-label="Nom du fichier miniature"
        />
        <select class="text-select" bind:value={config.format} aria-label="Format miniature">
          <option value="png">PNG</option>
          <option value="jpg">JPG</option>
        </select>
      </div>
      <button
        type="button"
        class="btn sm"
        disabled={studioX6.busy || !frameReview.projectId}
        onclick={async () => {
          const srcPath = sourceLocalPath?.trim() ?? '';
          if (!srcPath) {
            studioX6.lastError = 'Aucune frame source locale sélectionnée pour le détourage.';
            return;
          }
          const res = await studioX6.extractSubjectMask(srcPath, 0);
          if (res?.ok && res.cutoutPath) {
            const img = new Image();
            img.crossOrigin = 'anonymous';
            img.src = bridge.mediaUrl(res.cutoutPath);
            img.onload = () => {
              cutoutImage = img;
              cutoutBackend = res.backend;
            };
          }
        }}
      >
        {studioX6.busy ? 'Détourage ONNX…' : 'Détourer le sujet (ONNX)'}
      </button>
      {#if cutoutImage}
        <button
          type="button"
          class="btn sm"
          onclick={() => {
            cutoutImage = null;
            cutoutBackend = null;
          }}
        >
          Retirer détourage ({cutoutBackend ?? 'ONNX'})
        </button>
      {/if}
      <button
        type="button"
        class="btn sm primary thumb-export-btn"
        disabled={frameReview.exportingThumbnail || !frameReview.projectId}
        onclick={() => void handleExport()}
      >
        {frameReview.exportingThumbnail ? 'Export en cours…' : 'Exporter miniature 1280×720'}
      </button>
    </div>
  </aside>
</div>

<FrameReviewFeedSimulatorModal
  open={feedOpen}
  thumbnailDataUrl={feedDataUrl}
  videoTitle={app.activeProject.title}
  channelName={workspaceHub.activeChannel?.name ?? ''}
  durationLabel={feedDurationLabel}
  onClose={() => (feedOpen = false)}
/>

<style>
  .thumb-composer-root {
    flex: 1;
    min-height: 320px;
    display: flex;
    gap: 10px;
    padding: 8px;
    background: var(--bg-app);
    color: var(--text-primary);
    overflow: hidden;
  }
  .thumb-canvas-pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    border: 1px solid var(--separator);
    border-radius: 8px;
    background: var(--bg-panel);
    overflow: hidden;
  }
  .thumb-toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: nowrap;
    padding: 7px 10px;
    border-bottom: 1px solid var(--separator);
    overflow-x: auto;
  }
  .thumb-toolbar strong {
    font-size: 11px;
    letter-spacing: 0.06em;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .thumb-source-pill {
    font-size: 11px;
    color: var(--text-secondary);
    background: var(--bg-app);
    border: 1px solid var(--separator);
    border-radius: 999px;
    padding: 2px 8px;
    min-width: 0;
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .thumb-toolbar-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: nowrap;
    flex-shrink: 0;
  }
  .thumb-toolbar-actions .btn {
    white-space: nowrap;
    flex-shrink: 0;
  }
  .thumb-guide-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    color: var(--text-secondary);
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .thumb-stage-wrap {
    flex: 1;
    min-height: 200px;
    display: grid;
    place-items: center;
    padding: 14px;
    background: var(--bg-app);
    overflow: hidden;
  }
  .thumb-canvas {
    max-width: 100%;
    max-height: 100%;
    aspect-ratio: 16 / 9;
    border-radius: 8px;
    border: 1px solid var(--separator);
    background: var(--bg-panel);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.32);
  }
  .thumb-export-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-top: 1px solid var(--separator);
    background: var(--bg-panel);
  }
  .thumb-export-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    font-size: 11px;
  }
  .thumb-export-meta span {
    color: var(--text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .thumb-controls-pane {
    width: 332px;
    flex: 0 0 332px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-right: 2px;
  }
  .thumb-card {
    background: var(--bg-panel);
    border: 1px solid var(--separator);
    border-radius: 8px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .thumb-card-title {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-secondary);
  }
  .thumb-preset-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 5px;
  }
  .thumb-chip {
    border: 1px solid var(--separator);
    background: var(--bg-app);
    color: var(--text-primary);
    font-size: 10.5px;
    font-weight: 600;
    padding: 6px 4px;
    border-radius: 6px;
    cursor: pointer;
  }
  .thumb-chip:hover {
    background: var(--bg-surface-hover);
  }
  .thumb-chip.is-active {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent);
  }
  .thumb-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    color: var(--text-secondary);
    min-width: 0;
  }
  .thumb-two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    align-items: end;
  }
  .thumb-check-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-primary);
    cursor: pointer;
    padding-bottom: 4px;
  }
  .thumb-export-row {
    display: grid;
    grid-template-columns: 1fr 78px;
    gap: 6px;
  }
  .thumb-export-btn {
    width: 100%;
    height: 32px;
    font-weight: 700;
  }
  .thumb-audit-strip {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 8px 12px;
    border-top: 1px solid var(--separator);
    background: var(--warning-soft);
    font-size: 11.5px;
    color: var(--text-primary);
  }
  .thumb-audit-strip.is-ok {
    background: var(--success-soft);
  }
  .thumb-audit-strip.is-blocked {
    background: var(--error-soft);
  }
  .thumb-audit-strip > span,
  .thumb-audit-strip > strong {
    flex: 1;
    min-width: 0;
  }
  .thumb-audit-list {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding-left: 16px;
    color: var(--text-secondary);
  }
</style>
