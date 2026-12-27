import { bridge } from './ipc';
import { app } from './state.svelte';
import type { WorkspacePlatform } from './types';
import { workspaceHub } from './workspaceHub.svelte';

/** `null` : la source ne donne pas ce chiffre. Il ne vaut jamais zéro. */
export interface AudienceSnapshot {
  periodDays: number | null;
  views: number;
  avgViewDurationSec: number | null;
  avgViewPercentage: number | null;
  completionRatePct: number | null;
  ctrPct: number | null;
  subscribersGained: number | null;
  subscribersLost: number | null;
  medianRecentViews: number | null;
  capturedAtMs: number;
}

export interface AudienceVideo {
  externalVideoId: string;
  title: string;
  durationSec: number | null;
  views: number | null;
  hasRetentionCurve: boolean;
}

export interface AudienceOverview {
  channelId: string;
  platform: WorkspacePlatform;
  authState: 'not_connected' | 'connected' | 'reauth_required' | 'csv';
  externalHandle: string | null;
  snapshot: AudienceSnapshot | null;
  reachSyncedAtMs: number | null;
  videos: AudienceVideo[];
}

interface PendingConsent {
  attemptId: string;
  channelId: string;
  authorizeUrl: string;
}

type ConsentAttempt =
  | { status: 'idle' }
  | ({ status: 'pending' } & PendingConsent)
  | { status: 'connected'; attemptId: string; channelId: string; externalHandle: string | null }
  | { status: 'error'; attemptId: string; channelId: string; error: string };

type CsvImport =
  | { cancelled: true }
  | { level: 'overview'; videos: number; skippedRows: number }
  | { level: 'video'; points: number };

function count(value: number, singular: string, plural: string): string {
  return `${value.toLocaleString('fr-FR')} ${value > 1 ? plural : singular}`;
}

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Audience de la chaîne active. Le Rust reste l’autorité : chaque action publie `analytics.updated`. */
class AnalyticsStore {
  overview = $state<AudienceOverview | null>(null);
  loading = $state(false);
  busy = $state(false);
  error = $state('');
  /** Ce qui a manqué dans la dernière synchronisation, sans empêcher le reste. */
  warnings = $state<string[]>([]);
  /** Accord Google attendu ; il survit à la fermeture du panneau. */
  consent = $state<PendingConsent | null>(null);

  private loadSequence = 0;

  async load(): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId ?? '';
    const sequence = ++this.loadSequence;
    if (this.overview?.channelId !== channelId) {
      this.overview = null;
      this.error = '';
      this.warnings = [];
    }
    if (!channelId) return;
    this.loading = true;
    try {
      const [overview, attempt] = await Promise.all([
        bridge.call<AudienceOverview>('analytics.overview', { channelId }),
        bridge.call<ConsentAttempt>('analytics.oauth.status'),
      ]);
      if (sequence !== this.loadSequence) return;
      this.overview = overview;
      this.consent = attempt.status === 'pending' ? attempt : null;
    } catch (error) {
      if (sequence === this.loadSequence) this.error = errorText(error);
    } finally {
      if (sequence === this.loadSequence) this.loading = false;
    }
  }

  applyPush(payload: unknown): void {
    const { channelId } = payload as { channelId: string };
    if (channelId === workspaceHub.activeChannel?.channelId) void this.load();
  }

  /** L’accord peut arriver pendant que l’utilisateur est sur un autre écran. */
  applyConsent(payload: unknown): void {
    const attempt = payload as ConsentAttempt;
    if (attempt.status !== 'connected' && attempt.status !== 'error') return;
    this.consent = null;
    if (attempt.status === 'connected') {
      app.notify('success', `Compte YouTube relié${attempt.externalHandle ? ` : ${attempt.externalHandle}` : ''}.`);
      return;
    }
    if (attempt.channelId === workspaceHub.activeChannel?.channelId) this.error = attempt.error;
    app.notify('error', attempt.error);
  }

  async connectYouTube(): Promise<void> {
    await this.run(async (channelId) => {
      this.consent = await bridge.call<PendingConsent>('analytics.oauth.start', {
        channelId,
        openSystemBrowser: true,
      });
    });
  }

  async disconnectYouTube(): Promise<void> {
    await this.run(async (channelId) => {
      await bridge.call('analytics.oauth.disconnect', { channelId });
      app.notify('info', 'Compte YouTube déconnecté. Les chiffres enregistrés sont conservés.');
    });
  }

  async syncYouTube(): Promise<void> {
    await this.run(async (channelId) => {
      const report = await bridge.call<{ videos: number; curves: number; warnings: string[] }>(
        'analytics.sync_youtube',
        { channelId },
      );
      this.warnings = report.warnings;
      app.notify(
        'success',
        `Audience mise à jour : ${count(report.videos, 'vidéo', 'vidéos')}, ${count(report.curves, 'courbe', 'courbes')}.`,
      );
    });
  }

  async syncReach(): Promise<void> {
    await this.run(async (channelId) => {
      const report = await bridge.call<{ jobCreated: boolean; newReports: number; videosUpdated: number }>(
        'analytics.reporting_sync',
        { channelId },
      );
      if (report.jobCreated) {
        app.notify('info', 'Suivi des impressions créé. Google prépare le premier fichier en 24 à 48 h.');
      } else if (report.newReports === 0) {
        app.notify('info', 'Impressions et CTR déjà à jour.');
      } else {
        app.notify('success', `Impressions et CTR mis à jour : ${count(report.videosUpdated, 'vidéo', 'vidéos')}.`);
      }
    });
  }

  /** Le Rust ouvre le sélecteur de fichiers ; `video` importe la courbe d’une seule vidéo. */
  async importTikTokCsv(video?: { videoId: string; durationSec: number }): Promise<void> {
    await this.run(async (channelId) => {
      const report = await bridge.call<CsvImport>('analytics.import_tiktok_csv', { channelId, ...video });
      if ('cancelled' in report) return;
      if (report.level === 'video') {
        app.notify('success', `Courbe importée : ${count(report.points, 'point', 'points')}.`);
        return;
      }
      // L’export quotidien décrit la chaîne, sans aucune vidéo.
      app.notify(
        'success',
        report.videos === 0
          ? 'Vue d’ensemble TikTok importée.'
          : `CSV importé : ${count(report.videos, 'vidéo', 'vidéos')}.`,
      );
      if (report.skippedRows > 0) {
        this.warnings = [`${count(report.skippedRows, 'ligne illisible ignorée', 'lignes illisibles ignorées')} dans ce fichier.`];
      }
    });
  }

  private async run(action: (channelId: string) => Promise<void>): Promise<void> {
    const channelId = workspaceHub.activeChannel?.channelId;
    if (!channelId || this.busy) return;
    this.busy = true;
    this.error = '';
    this.warnings = [];
    try {
      await action(channelId);
    } catch (error) {
      this.error = errorText(error);
    } finally {
      this.busy = false;
    }
  }
}

export const analyticsStore = new AnalyticsStore();
