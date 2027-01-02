import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { workspaceHub } from './workspaceHub.svelte';

export type VisionMissionKind = 'niche_inspiration' | 'hook_30s_gate' | 'final_ab_audit';
export type VisionMissionState =
  | 'needs_media'
  | 'queued'
  | 'running_api'
  | 'ready_chat'
  | 'in_chat'
  | 'validating'
  | 'partial'
  | 'rejected'
  | 'accepted'
  | 'waiting_human'
  | 'applied'
  | 'cancelled';

export interface VisionVideoRef {
  videoRef: string;
  sourceKind: 'youtube_public' | 'local_mp4' | 'tiktok_url' | 'composition_preview';
  label: string;
  creatorId?: string | null;
  creatorTitle?: string | null;
  url?: string | null;
  localPath?: string | null;
  durationMs: number;
  isOurVideo: boolean;
  isVerticalShort: boolean;
}

export interface VisionMissionRecord {
  missionId: string;
  accountId: string;
  channelId: string;
  projectId: string;
  projectFolderId: string;
  targetKind: 'project' | 'niche';
  missionKind: VisionMissionKind;
  title: string;
  state: VisionMissionState;
  attempt: number;
  retryCount: number;
  engineUsed: string;
  rubricSha256: string;
  sourceFingerprint: string;
  videos: VisionVideoRef[];
  lastError: string;
  assembledReportSha256: string;
  assembledReportPath: string;
  chatReservedUntilMs?: number | null;
  previouslyCopied: boolean;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface PlannedCopyBatch {
  batchIndex: number;
  totalBatches: number;
  missionIds: string[];
  titles: string[];
  attachmentsDirs: string[];
}

export interface ReservedCopyBatch {
  batchIndex: number;
  totalBatches: number;
  missionIds: string[];
  promptText: string;
  attachmentsDirs: string[];
  attachmentFiles: string[];
}

export interface VisionPolicy {
  geminiApiConsent: boolean;
  autoContinueAfterReport: boolean;
  cloudReplacesStep16: boolean;
  hookAuditMode: 'off' | 'auto' | 'require';
  maxAutoFixCycles: number;
  autoPushOutboxOnHumanGate: boolean;
}

export interface VisionOutboxEntry {
  projectId: string;
  projectSlot: string;
  projectTitle: string;
  missionId: string;
  missionKind: VisionMissionKind;
  status: string;
  resolution: number;
  pushedAtMs: number;
  expiresAtMs: number;
  binariesPresent: boolean;
  totalBinaryBytes: number;
  dedupFingerprint: string;
  manifestPath: string;
  instructionsPath: string;
}

export interface VisionOutboxJob {
  jobId: string;
  projectId: string;
  compositionId?: string | null;
  compositionName: string;
  resolution: number;
  running: boolean;
  stage: 'queued' | 'rendering' | 'transcoding' | 'packaging' | 'uploading' | 'done' | 'cancelled' | 'error' | string;
  progress: number;
  message: string;
  projectSlot?: string | null;
  totalBinaryBytes?: number | null;
  deduplicated: boolean;
  evictedProjects: string[];
  error?: string | null;
}

export interface VisionOutboxStatus {
  backendUsed: string;
  driveDisconnected: boolean;
  activeBinaryProjects: number;
  maxBinaryProjects: number;
  totalBinaryBytes: number;
  maxTotalBytes: number;
  projects: VisionOutboxEntry[];
  warnings: string[];
  activeJob?: VisionOutboxJob | null;
}

export interface VisionOutboxPushReceipt {
  missionId: string;
  projectId: string;
  projectSlot: string;
  backendUsed: string;
  deduplicated: boolean;
  resolution: number;
  previewBytes: number;
  storyboardBytes: number;
  totalBinaryBytes: number;
  evictedProjects: string[];
  warnings: string[];
}

export interface VisionOutboxPurgeReport {
  backendUsed: string;
  purgedProjects: string[];
  freedBytes: number;
  warnings: string[];
}

export interface NicheInspirationFreshness {
  channelId: string;
  cachedVideoCount: number;
  distinctCreatorCount: number;
  readyForSynthesis: boolean;
  lastCachedAtMs?: number | null;
  ageDays?: number | null;
  episodesSinceRefresh: number;
  newOutlierDetected: boolean;
  needsRefresh: boolean;
  reasons: string[];
}

export type VisionReportSection = 'summary' | 'hook' | 'plans' | 'son' | 'corrections' | 'surpass';

interface InboxPollResult {
  reportsIngested?: number;
  driveDisconnected?: boolean;
  fallbackReason?: string | null;
  malformedFiles?: string[];
  warnings?: string[];
  notes?: string[];
}

/** Ce que la lecture de la boîte a donné, y compris les fichiers refusés et leur raison. */
function describeInbox(res: InboxPollResult): { ok: boolean; text: string } {
  const problems = [...(res.malformedFiles ?? []), ...(res.warnings ?? [])];
  const lines = [
    `${res.reportsIngested ?? 0} rapport(s) reçu(s).`,
    ...(res.fallbackReason ? [res.fallbackReason] : []),
    ...(res.notes ?? []),
    ...problems,
  ];
  return { ok: problems.length === 0, text: lines.join(' ') };
}

class VisionMissionsStore {
  missions = $state<VisionMissionRecord[]>([]);
  readyBatches = $state<PlannedCopyBatch[]>([]);
  policy = $state<VisionPolicy>({
    geminiApiConsent: false,
    autoContinueAfterReport: false,
    cloudReplacesStep16: false,
    hookAuditMode: 'auto',
    maxAutoFixCycles: 2,
    autoPushOutboxOnHumanGate: false,
  });
  freshness = $state<NicheInspirationFreshness | null>(null);
  outboxStatus = $state<VisionOutboxStatus | null>(null);
  outboxJob = $state<VisionOutboxJob | null>(null);
  driveConnected = $state(true);
  loading = $state(false);
  busyAction = $state<string | null>(null);
  feedback = $state<{ ok: boolean; text: string } | null>(null);
  lastCopiedBatch = $state<ReservedCopyBatch | null>(null);
  selectedReportSummary = $state<Record<string, unknown> | null>(null);
  verdictLoading = $state(false);
  /** Portée affichée : un rafraîchissement sans argument ne doit pas en changer. */
  private scopeFilter: { projectId?: string; channelId?: string } = {};
  private verdictRequest = 0;

  get readyChatMissions(): VisionMissionRecord[] {
    return this.missions.filter((m) => m.state === 'ready_chat');
  }

  get inChatMissions(): VisionMissionRecord[] {
    return this.missions.filter((m) => m.state === 'in_chat');
  }

  get needsMediaMissions(): VisionMissionRecord[] {
    return this.missions.filter((m) => m.state === 'needs_media');
  }

  get waitingHumanMissions(): VisionMissionRecord[] {
    return this.missions.filter((m) => m.state === 'waiting_human' || m.state === 'accepted');
  }

  async refresh(opts?: { projectId?: string; channelId?: string }): Promise<void> {
    if (opts) this.scopeFilter = opts;
    const { projectId, channelId } = this.scopeFilter;
    this.loading = true;
    try {
      const res = await bridge.call<{
        missions: VisionMissionRecord[];
        readyBatches: PlannedCopyBatch[];
        policy: VisionPolicy;
        driveConnected: boolean;
      }>('vision.list', {
        projectId: projectId || undefined,
        channelId: channelId || undefined,
      });
      this.missions = res.missions ?? [];
      this.readyBatches = res.readyBatches ?? [];
      if (res.policy) this.policy = res.policy;
      this.driveConnected = Boolean(res.driveConnected);
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.loading = false;
    }
  }

  async refreshFreshness(channelId?: string): Promise<void> {
    const cid = channelId || workspaceHub.activeChannel?.channelId;
    if (!cid) {
      this.freshness = null;
      return;
    }
    try {
      this.freshness = await bridge.call<NicheInspirationFreshness>('vision.cache_status', {
        channelId: cid,
      });
    } catch {
      this.freshness = null;
    }
  }

  async updatePolicy(
    scope: 'global' | 'project' | 'mission',
    patch: Partial<VisionPolicy>,
    scopeId?: string,
  ): Promise<void> {
    this.busyAction = 'policy';
    try {
      this.policy = await bridge.call<VisionPolicy>('vision.policy.set', {
        scope,
        scopeId,
        patch,
      });
      this.feedback = { ok: true, text: 'Préférence Vision enregistrée.' };
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async auditCurrentProject(missionKind: 'hook_30s_gate' | 'final_ab_audit'): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (!projectId) return;
    this.busyAction = missionKind;
    this.feedback = null;
    try {
      const res = await bridge.call<{ message?: string; fallbackToChat?: boolean }>(
        'vision.audit_project',
        {
          projectId,
          compositionId: studio.activeCompId || undefined,
          missionKind,
        },
      );
      this.feedback = {
        ok: true,
        text:
          res.message ||
          (res.fallbackToChat
            ? 'Mission ajoutée à la File Cloud (« À copier »).'
            : 'Audit vidéo Vision lancé.'),
      };
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async auditActiveNiche(channelId?: string): Promise<void> {
    const cid = channelId || workspaceHub.activeChannel?.channelId;
    if (!cid) return;
    this.busyAction = 'niche_inspiration';
    this.feedback = null;
    try {
      const res = await bridge.call<{ message?: string }>('vision.audit_niche', {
        channelId: cid,
      });
      this.feedback = {
        ok: true,
        text: res.message || 'Mission d’inspiration niche créée.',
      };
      await this.refresh();
      await this.refreshFreshness(cid);
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async copyNextBatch(explicitMissionIds?: string[]): Promise<void> {
    this.busyAction = 'copy_batch';
    this.feedback = null;
    try {
      const batch = await bridge.call<ReservedCopyBatch>('vision.copy_batch', {
        missionIds: explicitMissionIds,
      });
      try {
        await navigator.clipboard.writeText(batch.promptText);
      } catch {
        for (const id of batch.missionIds) {
          await bridge
            .call('vision.release', { missionId: id, returnToApi: false })
            .catch(() => undefined);
        }
        throw new Error('Copie presse-papiers refusée : réservation annulée.');
      }
      this.lastCopiedBatch = batch;
      this.feedback = {
        ok: true,
        text: `Prompt copié : ${batch.missionIds.length} mission(s) réservée(s) 24 h et retirée(s) de « À copier ».${
          batch.attachmentFiles.length > 0
            ? ` ${batch.attachmentFiles.length} fichier(s) à joindre dans a_joindre/.`
            : ''
        }`,
      };
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async releaseMission(missionId: string, returnToApi: boolean): Promise<void> {
    this.busyAction = `release:${missionId}`;
    try {
      await bridge.call('vision.release', { missionId, returnToApi });
      this.feedback = {
        ok: true,
        text: returnToApi ? 'Mission rendue à l’API gratuite.' : 'Mission replacée dans « À copier ».',
      };
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async runWithApi(missionId: string): Promise<void> {
    this.busyAction = `run:${missionId}`;
    try {
      const res = await bridge.call<{ message?: string }>('vision.run', { missionId });
      this.feedback = { ok: true, text: res.message || 'Exécution API terminée.' };
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async pickAttachMp4(sourceUrl: string): Promise<void> {
    this.busyAction = `attach:${sourceUrl}`;
    try {
      const res = await bridge.call<{ promotedMissions?: number }>('vision.pick_attach_mp4', {
        sourceUrl,
      });
      this.feedback = {
        ok: true,
        text: `MP4 associé (${res.promotedMissions ?? 0} mission(s) débloquée(s) pour l’API gratuite).`,
      };
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      if (!msg.toLowerCase().includes('annul')) {
        this.feedback = { ok: false, text: msg };
      }
    } finally {
      this.busyAction = null;
    }
  }

  async openAttachmentsFolder(missionId: string): Promise<void> {
    try {
      await bridge.call('vision.open_attachments', { missionId });
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    }
  }

  async pollInboxNow(): Promise<void> {
    this.busyAction = 'poll_inbox';
    try {
      const res = await bridge.call<InboxPollResult>('vision.poll_inbox', { force: true });
      this.driveConnected = !res.driveDisconnected;
      this.feedback = res.driveDisconnected
        ? {
            ok: false,
            text: 'Google Drive déconnecté : reconnectez Drive ou déposez le rapport en secours.',
          }
        : describeInbox(res);
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async dropFallbackReport(): Promise<void> {
    this.busyAction = 'drop_report';
    try {
      this.feedback = describeInbox(await bridge.call<InboxPollResult>('vision.drop_report', {}));
      await this.refresh();
    } catch (error) {
      const msg = error instanceof Error ? error.message : String(error);
      if (!msg.toLowerCase().includes('annul')) {
        this.feedback = { ok: false, text: msg };
      }
    } finally {
      this.busyAction = null;
    }
  }

  async applyMission(missionId: string): Promise<void> {
    this.busyAction = `apply:${missionId}`;
    try {
      const res = await bridge.call<{ applied?: boolean; notes?: string[] }>('vision.apply', {
        missionId,
      });
      const applied = Boolean(res.applied);
      this.feedback = {
        ok: applied,
        text: res.notes?.join(' ') || (applied ? 'Rapport appliqué.' : 'Rien n’a été appliqué.'),
      };
      await this.refresh();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  async loadReportSection(
    missionId: string,
    section: VisionReportSection = 'summary',
    videoRef?: string,
  ): Promise<void> {
    // Deux clics rapides : seule la dernière réponse demandée s'affiche.
    const request = ++this.verdictRequest;
    this.verdictLoading = true;
    try {
      const report = await bridge.call<Record<string, unknown>>('vision.show', {
        missionId,
        section,
        videoRef,
      });
      if (request === this.verdictRequest) this.selectedReportSummary = report;
    } catch (error) {
      if (request !== this.verdictRequest) return;
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      if (request === this.verdictRequest) this.verdictLoading = false;
    }
  }

  closeVerdict(): void {
    this.verdictRequest += 1;
    this.verdictLoading = false;
    this.selectedReportSummary = null;
  }

  async refreshOutboxStatus(projectId?: string): Promise<void> {
    try {
      const res = await bridge.call<VisionOutboxStatus>('vision.outbox.status', {
        projectId: projectId || undefined,
      });
      this.outboxStatus = res;
      if (res.activeJob !== undefined) {
        this.outboxJob = res.activeJob ?? null;
      }
      if (res.driveDisconnected) this.driveConnected = false;
    } catch {
      // Statut outbox facultatif.
    }
  }

  async pushToOutbox(opts: {
    missionId?: string;
    projectId?: string;
    compositionId?: string;
    resolution?: 240 | 360;
    includeStoryboard?: boolean;
    force?: boolean;
  }): Promise<VisionOutboxPushReceipt | null> {
    this.busyAction = `outbox:${opts.missionId ?? opts.projectId ?? 'active'}`;
    try {
      const res = await bridge.call<
        VisionOutboxPushReceipt & { started?: boolean; job?: VisionOutboxJob; message?: string }
      >('vision.outbox.push', {
        missionId: opts.missionId,
        projectId: opts.projectId,
        compositionId: opts.compositionId,
        resolution: opts.resolution ?? 360,
        includeStoryboard: opts.includeStoryboard ?? true,
        force: opts.force ?? false,
      });
      if (res.started && res.job) {
        this.outboxJob = res.job;
        const msg =
          res.message ||
          `Envoi Cloud lancé pour « ${res.job.compositionName} » (${res.job.resolution}p).`;
        this.feedback = { ok: true, text: msg };
        app.notify('info', msg);
        return null;
      }
      const mb = (res.totalBinaryBytes / (1024 * 1024)).toFixed(1);
      const evictedText =
        res.evictedProjects.length > 0
          ? ` (${res.evictedProjects.length} ancien(s) projet(s) purgé(s) par quota LRU)`
          : '';
      const text = res.deduplicated
        ? `Déjà à jour dans _vision_outbox/${res.projectSlot}/ (${res.resolution}p · ${mb} Mo).`
        : `Pack Cloud publié dans _vision_outbox/${res.projectSlot}/ (${res.resolution}p · ${mb} Mo)${evictedText}.`;
      this.feedback = { ok: true, text };
      app.notify('success', text);
      await Promise.all([this.refresh(), this.refreshOutboxStatus()]);
      return res;
    } catch (error) {
      const text = error instanceof Error ? error.message : String(error);
      this.feedback = { ok: false, text };
      app.notify('error', text);
      return null;
    } finally {
      this.busyAction = null;
    }
  }

  async cancelOutboxPush(): Promise<void> {
    try {
      await bridge.call('vision.outbox.purge', { cancel: true });
      app.notify('info', 'Annulation de l’envoi Cloud demandée…');
    } catch (error) {
      app.notify('error', error instanceof Error ? error.message : String(error));
    }
  }

  dismissOutboxJob(): void {
    if (this.outboxJob && !this.outboxJob.running) {
      this.outboxJob = null;
    }
  }

  async purgeOutbox(opts: { projectId?: string; all?: boolean }): Promise<void> {
    this.busyAction = opts.all ? 'outbox_purge:all' : `outbox_purge:${opts.projectId ?? 'active'}`;
    try {
      const res = await bridge.call<VisionOutboxPurgeReport>('vision.outbox.purge', opts);
      const mb = (res.freedBytes / (1024 * 1024)).toFixed(1);
      this.feedback = {
        ok: true,
        text:
          res.purgedProjects.length > 0
            ? `${res.purgedProjects.length} projet(s) purgé(s) de _vision_outbox/ (${mb} Mo libérés).`
            : 'Aucun binaire à purger dans _vision_outbox/.',
      };
      await this.refreshOutboxStatus();
    } catch (error) {
      this.feedback = {
        ok: false,
        text: error instanceof Error ? error.message : String(error),
      };
    } finally {
      this.busyAction = null;
    }
  }

  applyPush(payload: unknown): void {
    const data = payload as {
      message?: string | null;
      outboxJob?: VisionOutboxJob | null;
    } | null;
    if (data?.outboxJob) {
      const job = data.outboxJob;
      this.outboxJob = job;
      if (job.running) {
        return;
      }
      const text = job.error || job.message;
      const ok = job.stage === 'done';
      this.feedback = { ok, text };
      app.notify(ok ? 'success' : job.stage === 'cancelled' ? 'info' : 'error', text);
      void this.refresh();
      void this.refreshOutboxStatus();
      return;
    }
    const message = data?.message;
    if (message) this.feedback = { ok: true, text: message };
    void this.refresh();
    void this.refreshFreshness();
    void this.refreshOutboxStatus();
  }
}

export const visionMissions = new VisionMissionsStore();
