import { bridge } from './ipc';
import { settingsStore } from './settings.svelte';

export type ConnectionCategoryId =
  | 'google_youtube'
  | 'ai_media'
  | 'vault_backup'
  | 'free_media';

export interface ConnectionServiceStatus {
  id: string;
  label: string;
  category: ConnectionCategoryId;
  categoryLabel: string;
  usedBy: string[];
  authModes: string[];
  zeroCostNote: string;
  sharedNote: string | null;
  configured: boolean;
  authMode: string;
  source: string;
  maskedHint: string | null;
  extra: Record<string, unknown>;
  hasOAuthSetupGuide: boolean;
  guideUrl: string;
}

export interface ConnectionsStatusPayload {
  ok: boolean;
  totalCount: number;
  configuredCount: number;
  googleClientConfigured: boolean;
  oauthClients: {
    githubConfigured: boolean;
    githubHint: string | null;
    huggingfaceConfigured: boolean;
    huggingfaceHint: string | null;
  };
  services: ConnectionServiceStatus[];
}

export interface ConnectionGuideDetail {
  id: string;
  label: string;
  category: ConnectionCategoryId;
  categoryLabel: string;
  usedBy: string[];
  authModes: string[];
  zeroCostNote: string;
  sharedNote: string | null;
  guide: {
    url: string;
    urlLabel: string;
    steps: string[];
    securityTip: string;
  };
  oauthSetupGuide: {
    url: string;
    urlLabel: string;
    steps: string[];
  } | null;
}

export interface GithubDeviceFlowState {
  sessionId: string;
  userCode: string;
  verificationUri: string;
  expiresAtMs: number;
  intervalSec: number;
  status: 'pending' | 'connected' | 'expired' | 'denied';
  message: string | null;
  copied: boolean;
}

export class ConnectionsHubStore {
  status = $state<ConnectionsStatusPayload | null>(null);
  loading = $state(false);
  busyService = $state<string | null>(null);
  error = $state<string | null>(null);
  notice = $state<string | null>(null);
  focusServiceId = $state<string | null>(null);
  activeGuide = $state<ConnectionGuideDetail | null>(null);
  guideReturnFocusEl = $state<HTMLElement | null>(null);
  githubDevice = $state<GithubDeviceFlowState | null>(null);

  private pollTimer: ReturnType<typeof setTimeout> | null = null;

  get totalCount(): number {
    return this.status?.totalCount ?? 14;
  }

  get configuredCount(): number {
    return this.status?.configuredCount ?? 0;
  }

  setFocusService(serviceId: string | null) {
    this.focusServiceId = serviceId;
  }

  clearMessages() {
    this.error = null;
    this.notice = null;
  }

  async refresh(): Promise<void> {
    this.loading = true;
    try {
      const payload = await bridge.call<ConnectionsStatusPayload>('connections.status', {});
      this.status = payload;
      this.error = null;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.loading = false;
    }
  }

  async openGuide(serviceId: string, triggerEl?: HTMLElement | null): Promise<void> {
    this.guideReturnFocusEl = triggerEl ?? null;
    this.error = null;
    try {
      const res = await bridge.call<{ ok: boolean; service: ConnectionGuideDetail }>(
        'connections.guide',
        { service: serviceId },
      );
      this.activeGuide = res.service;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  closeGuide(): void {
    const returnEl = this.guideReturnFocusEl;
    this.activeGuide = null;
    this.guideReturnFocusEl = null;
    if (returnEl) {
      queueMicrotask(() => returnEl.focus());
    }
  }

  async openOfficialUrl(
    serviceId: string,
    target: 'guide' | 'oauth_setup' | 'device' = 'guide',
  ): Promise<void> {
    this.error = null;
    try {
      await bridge.call('connections.open_guide', { service: serviceId, target });
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async importGoogleDriveJson(): Promise<boolean> {
    this.busyService = 'google_drive';
    this.clearMessages();
    try {
      await settingsStore.importOAuthJson();
      await this.refresh();
      this.notice = 'Fichier Google Desktop importé.';
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busyService = null;
    }
  }

  async saveOAuthClientId(provider: 'github' | 'hf', clientId: string): Promise<boolean> {
    this.busyService = provider;
    this.clearMessages();
    try {
      await bridge.call('connections.oauth.client_set', {
        provider,
        clientId: clientId.trim(),
      });
      await this.refresh();
      this.notice = 'Client ID OAuth enregistré.';
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busyService = null;
    }
  }

  async deleteOAuthClientId(provider: 'github' | 'hf'): Promise<boolean> {
    this.busyService = provider;
    this.clearMessages();
    try {
      await bridge.call('connections.oauth.client_set', { provider, delete: true });
      await this.refresh();
      this.notice = 'Client ID OAuth retiré.';
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busyService = null;
    }
  }

  async startOAuth(provider: 'google_drive' | 'youtube' | 'github' | 'hf'): Promise<void> {
    this.busyService = provider;
    this.clearMessages();
    try {
      if (provider === 'github') {
        this.cancelGithubDeviceFlow();
        const res = await bridge.call<{
          ok: boolean;
          sessionId: string;
          userCode: string;
          verificationUri: string;
          expiresIn: number;
          interval: number;
        }>('connections.oauth.start', { provider: 'github' });
        this.githubDevice = {
          sessionId: res.sessionId,
          userCode: res.userCode,
          verificationUri: res.verificationUri,
          expiresAtMs: Date.now() + res.expiresIn * 1000,
          intervalSec: Math.max(5, res.interval),
          status: 'pending',
          message: null,
          copied: false,
        };
        this.scheduleGithubPoll(res.interval);
      } else {
        await bridge.call('connections.oauth.start', { provider });
        if (provider === 'google_drive') {
          await settingsStore.loadDriveStatus();
        }
        await this.refresh();
        this.notice = `Connexion OAuth ${provider} réussie.`;
      }
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.busyService = null;
    }
  }

  private scheduleGithubPoll(intervalSec: number) {
    if (this.pollTimer) {
      clearTimeout(this.pollTimer);
    }
    this.pollTimer = setTimeout(() => void this.pollGithubOnce(), Math.max(5, intervalSec) * 1000);
  }

  async pollGithubOnce(): Promise<void> {
    const active = this.githubDevice;
    if (!active || active.status !== 'pending') return;
    try {
      const res = await bridge.call<{
        ok: boolean;
        status: 'pending' | 'connected' | 'expired' | 'denied';
        interval?: number;
        message?: string;
      }>('connections.oauth.poll', {
        provider: 'github',
        sessionId: active.sessionId,
      });
      if (!this.githubDevice || this.githubDevice.sessionId !== active.sessionId) return;
      if (res.status === 'connected') {
        this.githubDevice = { ...active, status: 'connected', message: 'GitHub connecté.' };
        this.stopGithubPoll();
        await this.refresh();
        this.notice = 'GitHub connecté via Device Flow.';
      } else if (res.status === 'pending') {
        const nextInterval = Math.max(5, res.interval ?? active.intervalSec);
        this.githubDevice = { ...active, intervalSec: nextInterval };
        this.scheduleGithubPoll(nextInterval);
      } else {
        this.githubDevice = {
          ...active,
          status: res.status,
          message: res.message ?? 'Session interrompue.',
        };
        this.stopGithubPoll();
      }
    } catch (err) {
      this.stopGithubPoll();
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  stopGithubPoll() {
    if (this.pollTimer) {
      clearTimeout(this.pollTimer);
      this.pollTimer = null;
    }
  }

  cancelGithubDeviceFlow() {
    this.stopGithubPoll();
    this.githubDevice = null;
  }

  async copyGithubCode(): Promise<void> {
    const active = this.githubDevice;
    if (!active) return;
    try {
      await navigator.clipboard.writeText(active.userCode);
      this.githubDevice = { ...active, copied: true };
      setTimeout(() => {
        if (this.githubDevice && this.githubDevice.sessionId === active.sessionId) {
          this.githubDevice = { ...this.githubDevice, copied: false };
        }
      }, 2000);
    } catch {
      this.error = 'Impossible de copier le code automatiquement.';
    }
  }

  async disconnectOAuth(provider: 'google_drive' | 'youtube' | 'github' | 'hf'): Promise<void> {
    this.busyService = provider;
    this.clearMessages();
    try {
      await bridge.call('connections.oauth.disconnect', { provider });
      if (provider === 'google_drive') {
        await settingsStore.loadDriveStatus();
      }
      await this.refresh();
      this.notice = `Session ${provider} déconnectée.`;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    } finally {
      this.busyService = null;
    }
  }

  async saveApiKey(serviceId: string, values: Record<string, string | undefined>): Promise<boolean> {
    this.busyService = serviceId;
    this.clearMessages();
    try {
      switch (serviceId) {
        case 'gemini':
          await bridge.call('studio.audio.voice.api_key.save', { apiKey: values.apiKey ?? '' });
          break;
        case 'groq':
          await bridge.call('studio.captions.cloud_config', {
            provider: 'groq',
            apiKey: values.apiKey,
          });
          break;
        case 'cloudflare':
          if (values.accountId || values.apiKey) {
            await bridge.call('studio.captions.cloud_config', {
              provider: 'cloudflare',
              accountId: values.accountId || undefined,
              apiKey: values.apiKey || undefined,
            });
          }
          if (values.edgeUrl || values.edgeToken) {
            await bridge.call('studio.vault.config', {
              provider: values.edgeToken ? 'edge' : undefined,
              token: values.edgeToken || undefined,
              edgeUrl: values.edgeUrl || undefined,
            });
          }
          break;
        case 'hf':
        case 'github':
          await bridge.call('studio.vault.config', {
            provider: serviceId,
            token: values.token,
          });
          break;
        case 'b2':
          await bridge.call('studio.vault.config', {
            provider: 'b2',
            keyId: values.keyId || undefined,
            appKey: values.appKey || undefined,
            bucketId: values.bucketId || undefined,
          });
          break;
        case 'poof':
          await bridge.call('studio.frame_studio.cloud_config', {
            provider: 'poof',
            apiKey: values.apiKey,
          });
          break;
        case 'cloudinary':
        case 'imagekit':
          // Seuls les champs saisis partent : les autres gardent leur valeur enregistrée.
          await bridge.call('studio.frame_studio.cloud_config', { provider: serviceId, ...values });
          break;
        case 'youtube':
          await bridge.call('creators.api_key.save', { apiKey: values.apiKey ?? '' });
          break;
        case 'pexels':
        case 'pixabay':
          await bridge.call('home.sites.save_api_key', {
            providerId: serviceId,
            apiKey: values.apiKey ?? '',
          });
          break;
        default:
          throw new Error(`Service non pris en charge : ${serviceId}`);
      }
      await this.refresh();
      this.notice = 'Identifiant enregistré dans Windows Keyring.';
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busyService = null;
    }
  }

  async deleteApiKey(serviceId: string): Promise<boolean> {
    this.busyService = serviceId === 'cloudflare_edge' ? 'cloudflare' : serviceId;
    this.clearMessages();
    try {
      switch (serviceId) {
        case 'gemini':
          await bridge.call('studio.audio.voice.api_key.delete', {});
          break;
        case 'groq':
        case 'cloudflare':
          await bridge.call('studio.captions.cloud_config', { provider: serviceId, delete: true });
          break;
        case 'cloudflare_edge':
          await bridge.call('studio.vault.config', { provider: 'edge', delete: true });
          break;
        case 'hf':
        case 'github':
        case 'b2':
          await bridge.call('studio.vault.config', { provider: serviceId, delete: true });
          break;
        case 'poof':
        case 'cloudinary':
        case 'imagekit':
          await bridge.call('studio.frame_studio.cloud_config', { provider: serviceId, delete: true });
          break;
        case 'youtube':
          await bridge.call('creators.api_key.delete', {});
          break;
        case 'pexels':
        case 'pixabay':
          await bridge.call('home.sites.delete_api_key', { providerId: serviceId });
          break;
        default:
          throw new Error(`Suppression non prise en charge : ${serviceId}`);
      }
      await this.refresh();
      this.notice = 'Clé retirée de Windows Keyring.';
      return true;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      return false;
    } finally {
      this.busyService = null;
    }
  }
}

export const connectionsHub = new ConnectionsHubStore();
