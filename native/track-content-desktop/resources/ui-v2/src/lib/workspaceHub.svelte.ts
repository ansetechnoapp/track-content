import { bridge } from './ipc';
import type {
  ChannelDna,
  WorkspaceAccountSummary,
  WorkspaceBootstrapSummary,
  WorkspaceChannelSummary,
  WorkspaceCollaborationPreferences,
} from './types';

export type WorkspaceTab = 'account' | 'channels' | 'projects';
export type WorkspaceProjectRole = 'production' | 'benchmark';

export interface WorkspaceProjectBinding {
  channelId: string;
  accountId: string;
  role: WorkspaceProjectRole;
}

export interface AccountRequest {
  handle?: string;
  displayName?: string;
  email?: string;
  avatarColor?: string;
  pin?: string | null;
  currentPin?: string;
  collabPreferences?: WorkspaceCollaborationPreferences;
}

export interface ChannelRequest {
  accountId?: string;
  name?: string;
  slug?: string;
  nicheTopic?: string;
  language?: string;
  targetFormat?: '16:9' | '9:16';
  description?: string;
  accentColor?: string;
  dna?: Partial<ChannelDna>;
  archived?: boolean;
}

class WorkspaceHubStore {
  activeAccount = $state<WorkspaceAccountSummary | null>(null);
  activeChannel = $state<WorkspaceChannelSummary | null>(null);
  accounts = $state<WorkspaceAccountSummary[]>([]);
  channels = $state<WorkspaceChannelSummary[]>([]);
  projectChannelMap = $state<Record<string, WorkspaceProjectBinding>>({});
  locked = $state(false);
  accountCount = $state(0);
  channelCount = $state(0);
  projectCount = $state(0);
  loading = $state(false);
  error = $state('');
  modalOpen = $state(false);
  modalTab = $state<WorkspaceTab>('account');
  filterSidebarByChannel = $state(true);

  hydrateFromBootstrap(summary: WorkspaceBootstrapSummary): void {
    this.activeAccount = summary.activeAccount;
    this.activeChannel = summary.activeChannel;
    this.accounts = summary.accounts;
    this.channels = summary.channels;
    this.projectChannelMap = summary.projectChannelMap;
    this.locked = summary.locked;
    this.accountCount = summary.accountCount;
    this.channelCount = summary.channelCount;
    this.projectCount = summary.projectCount;
  }

  async refresh(): Promise<void> {
    const summary = await bridge.call<WorkspaceBootstrapSummary>('workspace.status');
    this.hydrateFromBootstrap(summary);
  }

  applyPush(payload: unknown): void {
    if (!payload || typeof payload !== 'object') return;
    this.hydrateFromBootstrap(payload as WorkspaceBootstrapSummary);
  }

  openModal(tab: WorkspaceTab = 'account'): void {
    this.modalTab = tab;
    this.modalOpen = true;
    this.error = '';
  }

  closeModal(): void {
    if (!this.locked) this.modalOpen = false;
  }

  async loginAccount(accountId: string, pin?: string): Promise<void> {
    await this.mutate('workspace.account.login', { accountId, pin });
    this.modalOpen = false;
  }

  async createAccount(payload: AccountRequest, activate = false): Promise<void> {
    await this.mutate('workspace.account.create', { request: payload, activate });
  }

  async updateAccount(accountId: string, payload: AccountRequest): Promise<void> {
    await this.mutate('workspace.account.update', { accountId, request: payload });
  }

  async lockAccount(): Promise<void> {
    await this.mutate('workspace.account.lock', {});
  }

  async unlockAccount(pin: string): Promise<void> {
    await this.mutate('workspace.account.unlock', { pin });
    this.modalOpen = false;
  }

  async createChannel(payload: ChannelRequest, activate = false): Promise<void> {
    await this.mutate('workspace.channel.create', { request: payload, activate });
  }

  async activateChannel(channelId: string): Promise<void> {
    await this.mutate('workspace.channel.activate', { channelId });
  }

  async updateChannel(channelId: string, payload: ChannelRequest): Promise<void> {
    await this.mutate('workspace.channel.update', { channelId, request: payload });
  }

  async assignProject(
    projectId: string,
    channelId: string,
    role: WorkspaceProjectRole = 'production',
  ): Promise<void> {
    await this.mutate('workspace.channel.assign_project', { projectId, channelId, role });
  }

  projectBelongsToActiveChannel(projectId: string): boolean {
    const binding = this.projectChannelMap[projectId];
    if (binding) return binding.channelId === this.activeChannel?.channelId;
    return this.activeChannel?.isDefault ?? false;
  }

  channelForProject(projectId: string): WorkspaceChannelSummary | null {
    const binding = this.projectChannelMap[projectId];
    if (!binding) return null;
    return this.channels.find((channel) => channel.channelId === binding.channelId) ?? null;
  }

  private async mutate(method: string, params: Record<string, unknown>): Promise<void> {
    this.loading = true;
    this.error = '';
    try {
      await bridge.call(method, params);
      await this.refresh();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      throw error;
    } finally {
      this.loading = false;
    }
  }
}

export const workspaceHub = new WorkspaceHubStore();
