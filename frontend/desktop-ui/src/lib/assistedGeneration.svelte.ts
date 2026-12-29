/**
 * Store Svelte 5 de la File Multi-Projets « Prompts & Génération Assistée » (Lot C).
 * Centralise les prompts IA externes (Vidéo IA, Images Flow escaladées, Upsampler),
 * l'armement CEF 1-clic et le suivi de livraison (_assisted_inbox / téléchargement CEF / dépôt).
 */

import { bridge } from './ipc';
import { app } from './state.svelte';
import { browser } from './browser.svelte';

export type AssistedJobKind =
  | 'ai_video_clip'
  | 'ai_image_escalated'
  | 'ai_video_upscale'
  | 'audio_or_voice_external';

export type AssistedJobState = 'queued' | 'armed' | 'completed' | 'cancelled';

export interface AssistedPromptJob {
  jobId: string;
  projectId: string;
  projectTitle: string;
  folderId: string;
  channelId: string;
  passageId: string | null;
  kind: AssistedJobKind;
  providerId: string;
  providerLabel: string;
  targetUrl: string;
  allowedHosts: string[];
  modelHint: string | null;
  aspectRatio: string;
  dispatchStrategy: string;
  promptText: string;
  negativePrompt: string | null;
  anchorImagePath: string | null;
  expectedResolution: string | null;
  needsUpscale: boolean;
  recommendedUpscaler: string | null;
  needsEndcardTrimMs: number;
  state: AssistedJobState;
  armedPageId: number | null;
  armedAtMs: number | null;
  deliveredPath: string | null;
  deliveredSha256: string | null;
  deliveryOrigin: string | null;
  notes: string | null;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface AssistedQueueSummary {
  queuedCount: number;
  armedCount: number;
  pendingCount: number;
  completedCount: number;
  armedJobId: string | null;
  armedProjectTitle: string | null;
  armedProviderLabel: string | null;
}

export interface AssistedBatchCopyResult {
  providerId: string;
  providerLabel: string;
  targetUrl: string;
  jobIds: string[];
  count: number;
  copyText: string;
}

class AssistedGenerationStore {
  jobs = $state<AssistedPromptJob[]>([]);
  summary = $state<AssistedQueueSummary>({
    queuedCount: 0,
    armedCount: 0,
    pendingCount: 0,
    completedCount: 0,
    armedJobId: null,
    armedProjectTitle: null,
    armedProviderLabel: null,
  });
  loading = $state(false);
  busyJobId = $state<string | null>(null);
  polling = $state(false);
  error = $state<string | null>(null);
  filterScope = $state<'all' | 'project'>('all');
  filterProvider = $state<string>('all');
  showCompleted = $state(false);

  get pendingJobs(): AssistedPromptJob[] {
    return this.jobs.filter((j) => j.state === 'queued' || j.state === 'armed');
  }

  get armedJobs(): AssistedPromptJob[] {
    return this.jobs.filter((j) => j.state === 'armed');
  }

  get activeArmedJob(): AssistedPromptJob | null {
    return this.armedJobs[0] ?? null;
  }

  get filteredJobs(): AssistedPromptJob[] {
    const activePid = app.activeProject.projectId;
    return this.jobs.filter((j) => {
      if (!this.showCompleted && (j.state === 'completed' || j.state === 'cancelled')) {
        return false;
      }
      if (this.filterScope === 'project' && activePid && j.projectId !== activePid) {
        return false;
      }
      if (this.filterProvider !== 'all' && j.providerId !== this.filterProvider) {
        return false;
      }
      return true;
    });
  }

  get availableProviders(): Array<{ id: string; label: string; pending: number }> {
    const map = new Map<string, { id: string; label: string; pending: number }>();
    for (const j of this.jobs) {
      const cur = map.get(j.providerId) ?? { id: j.providerId, label: j.providerLabel, pending: 0 };
      if (j.state === 'queued' || j.state === 'armed') cur.pending += 1;
      map.set(j.providerId, cur);
    }
    return [...map.values()].sort((a, b) => b.pending - a.pending);
  }

  async refresh(): Promise<void> {
    if (this.loading) return;
    this.loading = true;
    this.error = null;
    try {
      const res = await bridge.call<{
        ok: boolean;
        summary: AssistedQueueSummary;
        jobs: AssistedPromptJob[];
      }>('assisted.list', { includeDone: true });
      this.jobs = res.jobs ?? [];
      if (res.summary) this.summary = res.summary;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.loading = false;
    }
  }

  applyPush(_payload: unknown): void {
    void this.refresh();
  }

  async copyPrompt(job: AssistedPromptJob): Promise<void> {
    try {
      await navigator.clipboard.writeText(job.promptText);
      app.notify('success', `Prompt copié (${job.jobId} · ${job.projectTitle}).`);
    } catch {
      app.notify('error', 'Copie dans le presse-papiers impossible.');
    }
  }

  async openAndArmInBrowser(job: AssistedPromptJob): Promise<void> {
    this.busyJobId = job.jobId;
    try {
      await navigator.clipboard.writeText(job.promptText).catch(() => undefined);
      await bridge.call('assisted.arm', { jobId: job.jobId });
      await this.refresh();
      app.openScreen('browser');
      browser.openUrl(job.targetUrl, true);
      app.notify(
        'info',
        `Armé pour « ${job.projectTitle} » · prompt copié. Télécharge le résultat dans l'onglet ouvert.`,
      );
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    } finally {
      this.busyJobId = null;
    }
  }

  async disarm(jobId: string): Promise<void> {
    this.busyJobId = jobId;
    try {
      await bridge.call('assisted.disarm', { jobId });
      await this.refresh();
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    } finally {
      this.busyJobId = null;
    }
  }

  async pickAndDeliver(job: AssistedPromptJob): Promise<void> {
    this.busyJobId = job.jobId;
    try {
      const res = await bridge.call<{ ok: boolean; cancelled?: boolean }>('assisted.pick_deliver', {
        jobId: job.jobId,
      });
      if (!res.cancelled) {
        await this.refresh();
        app.notify('success', `Média livré et scellé dans « ${job.projectTitle} ».`);
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    } finally {
      this.busyJobId = null;
    }
  }

  async cancel(jobId: string): Promise<void> {
    this.busyJobId = jobId;
    try {
      await bridge.call('assisted.cancel', { jobId });
      await this.refresh();
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    } finally {
      this.busyJobId = null;
    }
  }

  async copyBatch(providerId?: string): Promise<void> {
    try {
      const res = await bridge.call<{ ok: boolean; batch: AssistedBatchCopyResult }>(
        'assisted.copy_batch',
        {
          providerId: providerId && providerId !== 'all' ? providerId : undefined,
          projectId:
            this.filterScope === 'project' && app.activeProject.projectId
              ? app.activeProject.projectId
              : undefined,
          maxItems: 6,
        },
      );
      await navigator.clipboard.writeText(res.batch.copyText);
      app.notify(
        'success',
        `Lot de ${res.batch.count} prompt(s) copié (${res.batch.providerLabel}).`,
      );
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    }
  }

  async pollInboxNow(): Promise<void> {
    if (this.polling) return;
    this.polling = true;
    try {
      const res = await bridge.call<{
        ok: boolean;
        report: { deliveredJobIds: string[]; entriesScanned: number };
      }>('assisted.poll_inbox');
      await this.refresh();
      const count = res.report?.deliveredJobIds?.length ?? 0;
      if (count > 0) {
        app.notify('success', `${count} média(s) ingéré(s) depuis Drive _assisted_inbox/.`);
      } else {
        app.notify('info', 'Boîte Drive _assisted_inbox/ vérifiée : aucun nouveau fichier stable.');
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    } finally {
      this.polling = false;
    }
  }
}

export const assistedGeneration = new AssistedGenerationStore();
