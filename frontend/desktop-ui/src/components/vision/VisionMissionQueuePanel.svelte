<script lang="ts">
  import Icon from '../Icon.svelte';
  import VisionVerdict from './VisionVerdict.svelte';
  import {
    visionMissions,
    type VisionMissionRecord,
    type VisionMissionState,
    type VisionPolicy,
  } from '../../lib/visionMissions.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  let {
    scope = 'all',
    projectId = '',
    channelId = '',
    compact = false,
  }: {
    scope?: 'all' | 'project' | 'niche';
    projectId?: string;
    channelId?: string;
    compact?: boolean;
  } = $props();

  $effect(() => {
    const pid = scope === 'project' ? projectId || app.activeProject.projectId : undefined;
    const cid = scope === 'niche' ? channelId || workspaceHub.activeChannel?.channelId : undefined;
    void visionMissions.refresh({ projectId: pid, channelId: cid });
    void visionMissions.refreshOutboxStatus();
    if (cid) void visionMissions.refreshFreshness(cid);
  });

  const filteredMissions = $derived.by(() => {
    const pid = projectId || app.activeProject.projectId;
    const cid = channelId || workspaceHub.activeChannel?.channelId || '';
    return visionMissions.missions.filter((m) => {
      if (scope === 'project' && pid) return m.projectId === pid;
      if (scope === 'niche' && cid) return m.channelId === cid && m.targetKind === 'niche';
      return true;
    });
  });

  // Seules les missions affichées ici peuvent être copiées par le bouton du haut.
  const scopedBatches = $derived.by(() => {
    const visible = new Set(filteredMissions.map((m) => m.missionId));
    return visionMissions.readyBatches
      .map((batch) => batch.missionIds.filter((id) => visible.has(id)))
      .filter((ids) => ids.length > 0);
  });

  const hasReport = (m: VisionMissionRecord) => Boolean(m.assembledReportSha256);
  const canApply = (m: VisionMissionRecord) => m.state === 'accepted' || m.state === 'waiting_human';
  const canCopy = (m: VisionMissionRecord) =>
    m.state === 'ready_chat' ||
    m.state === 'partial' ||
    m.state === 'rejected' ||
    (m.state === 'waiting_human' && !hasReport(m));
  const canRunApi = (m: VisionMissionRecord) =>
    m.state === 'queued' ||
    m.state === 'ready_chat' ||
    m.state === 'partial' ||
    m.state === 'rejected';
  const canShow = (m: VisionMissionRecord) =>
    canApply(m) || m.state === 'applied' || m.state === 'partial';

  type PolicySwitch =
    | 'geminiApiConsent'
    | 'autoContinueAfterReport'
    | 'cloudReplacesStep16'
    | 'autoPushOutboxOnHumanGate';

  const outboxQuotaLabel = $derived.by(() => {
    const st = visionMissions.outboxStatus;
    if (!st || st.driveDisconnected) return null;
    const usedMb = (st.totalBinaryBytes / (1024 * 1024)).toFixed(1);
    const maxMb = Math.round(st.maxTotalBytes / (1024 * 1024));
    return `Pool _vision_outbox : ${st.activeBinaryProjects}/${st.maxBinaryProjects} projets · ${usedMb} / ${maxMb} Mo`;
  });

  async function toggle(event: Event, key: PolicySwitch): Promise<void> {
    const box = event.currentTarget as HTMLInputElement;
    const pid = scope === 'project' ? projectId || app.activeProject.projectId : '';
    const patch: Partial<VisionPolicy> = { [key]: box.checked };
    if (key === 'autoContinueAfterReport' && pid) {
      await visionMissions.updatePolicy('project', patch, pid);
    } else {
      await visionMissions.updatePolicy('global', patch);
    }
    // Refus ou panne : la case revient au réglage réellement enregistré.
    box.checked = visionMissions.policy[key];
  }

  function stateLabel(state: VisionMissionState): string {
    switch (state) {
      case 'needs_media':
        return 'MP4 local requis';
      case 'queued':
        return 'En file API';
      case 'running_api':
        return 'Visionnage API…';
      case 'ready_chat':
        return 'À copier';
      case 'in_chat':
        return 'Copiée · attente Drive (24h)';
      case 'validating':
        return 'Validation…';
      case 'partial':
        return 'Complément requis';
      case 'rejected':
        return 'Refusé (creux)';
      case 'accepted':
        return 'Rapport accepté';
      case 'waiting_human':
        return 'En attente de validation';
      case 'applied':
        return 'Appliqué ✓';
      case 'cancelled':
        return 'Annulé';
    }
  }

  function stateTone(state: VisionMissionState): string {
    if (state === 'accepted' || state === 'applied') return 'ok';
    if (state === 'needs_media' || state === 'partial' || state === 'rejected') return 'warn';
    if (state === 'ready_chat' || state === 'in_chat' || state === 'running_api') return 'accent';
    return 'idle';
  }

  function missionKindLabel(m: VisionMissionRecord): string {
    if (m.missionKind === 'niche_inspiration') return 'Inspiration Niche';
    if (m.missionKind === 'hook_30s_gate') return 'Hook 0–30 s';
    return 'Audit Final A/B';
  }

  function formatDuration(ms: number): string {
    if (!ms || ms <= 0) return '—';
    const sec = Math.round(ms / 1000);
    const min = Math.floor(sec / 60);
    const rem = sec % 60;
    return min > 0 ? `${min}m${String(rem).padStart(2, '0')}s` : `${sec}s`;
  }
</script>

<section class="vm-root" class:compact aria-label="File de Missions Vision Cloud">
  <header class="vm-head">
    <div class="vm-head-left">
      <span class="vm-eyebrow">
        <Icon name="sparkles" size={11} />
        VISION CLOUD · API GRATUITE → RELAIS CHAT &amp; _vision_inbox
      </span>
      <h3 class="vm-title">
        {scope === 'project'
          ? 'Audits vidéo du projet'
          : scope === 'niche'
            ? 'Inspiration multi-références de la niche'
            : 'File Cloud multi-projets & multi-niches'}
      </h3>
    </div>

    <div class="vm-head-actions">
      {#if scopedBatches.length > 0}
        <button
          type="button"
          class="btn primary sm"
          disabled={visionMissions.busyAction !== null}
          onclick={() => void visionMissions.copyNextBatch(scopedBatches[0])}
        >
          <Icon name="copy" size={12} />
          Copier le lot 1/{scopedBatches.length} ({scopedBatches[0].length})
        </button>
      {/if}
      {#if outboxQuotaLabel}
        <span class="vm-pill mono" title="Plafond automatique multi-projets Google Drive (éviction LRU)">
          {outboxQuotaLabel}
        </span>
      {/if}
      {#if visionMissions.outboxStatus && visionMissions.outboxStatus.activeBinaryProjects > 0}
        <button
          type="button"
          class="btn sm"
          disabled={visionMissions.busyAction !== null}
          title="Supprime définitivement les binaires lourds de _vision_outbox/ (politique anti-corbeille)"
          onclick={() => void visionMissions.purgeOutbox({ all: true })}
        >
          <Icon name="trash" size={12} />
          Purger binaires Drive
        </button>
      {/if}
      <button
        type="button"
        class="btn sm"
        disabled={visionMissions.busyAction !== null}
        title="Scrutation ciblée de _vision_inbox sur Google Drive (.json et .zip)"
        onclick={() => void visionMissions.pollInboxNow()}
      >
        <Icon name="refresh" size={12} />
        Vérifier _vision_inbox
      </button>
    </div>
  </header>

  <div class="vm-policy-bar">
    <label class="vm-toggle" title="En mode gratuit, Google peut utiliser les vidéos envoyées à l’API pour améliorer ses produits.">
      <input
        type="checkbox"
        checked={visionMissions.policy.geminiApiConsent}
        disabled={visionMissions.busyAction !== null}
        onchange={(e) => void toggle(e, 'geminiApiConsent')}
      />
      <span>API Gemini gratuite autorisée (accord unique)</span>
    </label>

    <label class="vm-toggle" title="Non = vous attend après chaque rapport ; Oui = continue automatiquement sur rapport accepté (sauf P0 persistant).">
      <input
        type="checkbox"
        checked={visionMissions.policy.autoContinueAfterReport}
        disabled={visionMissions.busyAction !== null}
        onchange={(e) => void toggle(e, 'autoContinueAfterReport')}
      />
      <span>Continuer auto après rapport Cloud</span>
    </label>

    <label class="vm-toggle" title="Préférence enregistrée, sans effet pour l'instant : l'étape 16 reste à valider dans le plan.">
      <input
        type="checkbox"
        checked={visionMissions.policy.cloudReplacesStep16}
        disabled={visionMissions.busyAction !== null}
        onchange={(e) => void toggle(e, 'cloudReplacesStep16')}
      />
      <span>La revue Cloud remplace ma revue des segments (Étape 16)</span>
    </label>

    <label class="vm-toggle" title="Publie automatiquement le Cloud Review Pack dans _vision_outbox/<projectId>/ lors des portes humaines.">
      <input
        type="checkbox"
        checked={visionMissions.policy.autoPushOutboxOnHumanGate}
        disabled={visionMissions.busyAction !== null}
        onchange={(e) => void toggle(e, 'autoPushOutboxOnHumanGate')}
      />
      <span>Envoi auto vers _vision_outbox/ (portes humaines)</span>
    </label>
  </div>

  {#if !visionMissions.driveConnected}
    <div class="vm-banner warn" role="status">
      <span>Google Drive déconnecté : la détection auto `_vision_inbox` est en pause.</span>
      <div class="vm-banner-actions">
        <button type="button" class="btn xs" onclick={() => app.openScreen('settings')}>
          Reconnecter Drive
        </button>
        <button type="button" class="btn xs" onclick={() => void visionMissions.dropFallbackReport()}>
          Déposer un rapport (.json / .zip)
        </button>
      </div>
    </div>
  {/if}

  {#if visionMissions.outboxJob}
    {@const job = visionMissions.outboxJob}
    {@const pct = Math.round(Math.max(0, Math.min(1, job.progress)) * 100)}
    <div
      class="vm-banner"
      class:ok={job.stage === 'done'}
      class:err={job.stage === 'error'}
      role={job.stage === 'error' ? 'alert' : 'status'}
    >
      <span>
        <strong>Drive Cloud · {job.compositionName}</strong> ({job.resolution}p{#if job.running} · {pct} %{/if}) — {job.error || job.message}
      </span>
      <div class="vm-banner-actions">
        {#if job.running}
          <progress value={pct} max="100" aria-label="Progression de l'envoi Cloud"></progress>
          <button type="button" class="btn xs" onclick={() => void visionMissions.cancelOutboxPush()}>
            Annuler
          </button>
        {:else}
          <button type="button" class="btn xs" onclick={() => visionMissions.dismissOutboxJob()}>
            OK
          </button>
        {/if}
      </div>
    </div>
  {/if}

  {#if visionMissions.feedback}
    <div class="vm-banner" class:ok={visionMissions.feedback.ok} class:err={!visionMissions.feedback.ok} role="status">
      <span>{visionMissions.feedback.text}</span>
      <button type="button" class="btn xs" onclick={() => (visionMissions.feedback = null)}>
        Fermer
      </button>
    </div>
  {/if}

  {#if filteredMissions.length === 0}
    <p class="vm-empty">
      Aucune mission Vision en file. Les audits API gratuits passent automatiquement ; les missions
      en attente de relais Chat Cloud apparaissent ici prêtes à copier par petits lots.
    </p>
  {:else}
    <div class="vm-list">
      {#each filteredMissions as mission (mission.missionId)}
        <article class="vm-item">
          <div class="vm-item-head">
            <div class="vm-item-meta">
              <span class="vm-pill {stateTone(mission.state)}">{stateLabel(mission.state)}</span>
              <span class="vm-pill">{missionKindLabel(mission)}</span>
              {#if mission.projectFolderId}
                <span class="vm-pill mono">Projet {mission.projectFolderId}</span>
              {:else}
                <span class="vm-pill mono">Niche {mission.channelId}</span>
              {/if}
              {#if mission.previouslyCopied && mission.state === 'ready_chat'}
                <span class="vm-pill warn">Déjà copiée hier</span>
              {/if}
            </div>
            <strong class="vm-item-title">{mission.title}</strong>
          </div>

          <div class="vm-videos">
            {#each mission.videos as video (video.videoRef)}
              <div class="vm-video-row">
                <span class="vm-video-label">
                  {video.label} · <span class="mono">{formatDuration(video.durationMs)}</span>
                </span>
                {#if video.url}
                  <span class="vm-video-url mono">{video.url}</span>
                {/if}
                {#if video.sourceKind === 'tiktok_url' && !video.localPath && video.url}
                  <button
                    type="button"
                    class="btn xs primary"
                    onclick={() => void visionMissions.pickAttachMp4(video.url!)}
                  >
                    Associer un MP4
                  </button>
                {:else if video.localPath}
                  <span class="vm-pill ok mono">MP4 prêt</span>
                {/if}
              </div>
            {/each}
          </div>

          {#if mission.lastError}
            <div class="vm-error-note">{mission.lastError}</div>
          {/if}

          <div class="vm-item-actions">
            {#if canRunApi(mission)}
              <button
                type="button"
                class="btn xs"
                disabled={visionMissions.busyAction !== null}
                onclick={() => void visionMissions.runWithApi(mission.missionId)}
              >
                Tenter API gratuite
              </button>
            {/if}
            {#if canCopy(mission)}
              <button
                type="button"
                class="btn xs primary"
                disabled={visionMissions.busyAction !== null}
                onclick={() => void visionMissions.copyNextBatch([mission.missionId])}
              >
                {mission.state === 'ready_chat' ? 'Copier ce prompt' : 'Copier le complément'}
              </button>
            {/if}
            {#if mission.state === 'in_chat'}
              <button
                type="button"
                class="btn xs"
                onclick={() => void visionMissions.releaseMission(mission.missionId, false)}
              >
                Recopier
              </button>
              <button
                type="button"
                class="btn xs"
                onclick={() => void visionMissions.releaseMission(mission.missionId, true)}
              >
                Rendre à l’API
              </button>
            {/if}
            {#if mission.videos.some((v) => Boolean(v.localPath))}
              <button
                type="button"
                class="btn xs"
                disabled={visionMissions.busyAction !== null}
                title="Publie preview.mp4 + storyboard.zip + INSTRUCTIONS.md dans _vision_outbox/ sur Google Drive"
                onclick={() =>
                  void visionMissions.pushToOutbox({
                    missionId: mission.missionId,
                    projectId: mission.projectId || undefined,
                    resolution: 360,
                    includeStoryboard: true,
                  })}
              >
                Envoyer vers Drive Cloud
              </button>
              <button
                type="button"
                class="btn xs"
                title="Ouvre le dossier a_joindre/ pour glisser-déposer le MP4 360p dans Gemini Web"
                onclick={() => void visionMissions.openAttachmentsFolder(mission.missionId)}
              >
                Ouvrir a_joindre/
              </button>
            {/if}
            {#if canShow(mission)}
              <button
                type="button"
                class="btn xs"
                onclick={() => void visionMissions.loadReportSection(mission.missionId, 'summary')}
              >
                Voir le Verdict
              </button>
            {/if}
            {#if canApply(mission)}
              <button
                type="button"
                class="btn xs primary"
                disabled={visionMissions.busyAction !== null || !hasReport(mission)}
                title={hasReport(mission)
                  ? 'Ajoute les corrections P0/P1 au plan en une seule étape'
                  : 'Le rapport est incomplet : copie d’abord le complément demandé'}
                onclick={() => void visionMissions.applyMission(mission.missionId)}
              >
                Appliquer
              </button>
            {/if}
          </div>

          {#if visionMissions.selectedReportSummary?.missionId === mission.missionId}
            <VisionVerdict {mission} report={visionMissions.selectedReportSummary} />
          {/if}
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .vm-root {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius-panel);
    background: var(--bg-panel);
    border: 1px solid var(--separator);
  }
  .vm-root.compact {
    padding: 8px 10px;
    gap: 8px;
  }
  .vm-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 10px;
    flex-wrap: wrap;
  }
  .vm-head-left {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .vm-eyebrow {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }
  .vm-title {
    margin: 0;
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text-primary);
  }
  .vm-head-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .vm-policy-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 16px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
  .vm-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
    cursor: pointer;
  }
  .vm-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    font-size: 11.5px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
  .vm-banner.ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .vm-banner.warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .vm-banner.err {
    background: var(--error-soft);
    color: var(--error);
  }
  .vm-banner-actions {
    display: flex;
    gap: 6px;
  }
  .vm-empty {
    margin: 0;
    font-size: 12px;
    color: var(--text-muted);
  }
  .vm-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .vm-item {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    border: 1px solid var(--separator);
  }
  .vm-item-head {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .vm-item-meta {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
    align-items: center;
  }
  .vm-item-title {
    font-size: 12.5px;
    color: var(--text-primary);
  }
  .vm-pill {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--bg-elevated);
    color: var(--text-secondary);
  }
  .vm-pill.ok {
    background: var(--success-soft);
    color: var(--success);
  }
  .vm-pill.warn {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .vm-pill.accent {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .vm-videos {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .vm-video-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 11px;
    color: var(--text-secondary);
  }
  .vm-video-url {
    font-size: 10.5px;
    color: var(--text-muted);
    max-width: 340px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .vm-error-note {
    font-size: 11px;
    color: var(--warning);
  }
  .vm-item-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
</style>
