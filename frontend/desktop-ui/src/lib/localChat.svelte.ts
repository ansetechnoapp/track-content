/**
 * Store Svelte 5 du Chat multi-abonnements intégré (Claude Code, Codex CLI, Antigravity agy.exe).
 */

import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { textAudio } from './textAudio.svelte';
import { activePlanner } from './activePlanner.svelte';
import {
  createDragEntity,
  registerChatEntityHandler,
  subscribeCanvasPointerDrag,
  type CanvasPointerDragSnapshot,
  type TcDragEntity,
} from './dragEntity';

export type ChatEffort = 'low' | 'medium' | 'high' | 'xhigh';
export type ChatMode = 'conseil' | 'studio';

export interface LocalProviderInfo {
  providerId: string;
  label: string;
  shortLabel: string;
  installed: boolean;
  ready: boolean;
  statusLabel: string;
  binaryPath: string | null;
  version: string | null;
  subscriptionNote: string;
  installHint: string;
}

export interface UnifiedChatModel {
  providerId: string;
  providerLabel: string;
  providerReady: boolean;
  providerStatus: string;
  modelId: string;
  displayName: string;
  description: string;
  contextLabel: string;
  supportsEffort: boolean;
  defaultEffort: string;
  discovered: boolean;
  favorite: boolean;
}

export interface ChatThreadItem {
  threadId: string;
  projectId: string;
  title: string;
  providerId: string;
  modelId: string;
  effort: string;
  mode: string;
  providerSessionId: string | null;
  providerSessionProvider: string | null;
  draftText: string;
  draftEntities: TcDragEntity[];
  status: string;
  messageCount: number;
  createdAtMs: number;
  updatedAtMs: number;
}

export interface ChatToolEvent {
  name: string;
  status: string;
  summary: string;
}

export interface ChatMessageItem {
  messageId: string;
  threadId: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  providerId: string;
  modelId: string;
  effort: string;
  mode: string;
  entities: TcDragEntity[];
  tools: ChatToolEvent[];
  status: 'complete' | 'streaming' | 'cancelled' | 'error';
  errorText: string | null;
  createdAtMs: number;
}

interface StatusPayload {
  providers: LocalProviderInfo[];
  models: UnifiedChatModel[];
  favorites: Array<{ providerId: string; modelId: string }>;
  readyCount: number;
}

export function formatTimecodeShort(us: number): string {
  const sec = Math.max(0, us) / 1_000_000;
  const m = Math.floor(sec / 60);
  const s = sec - m * 60;
  return `${String(m).padStart(2, '0')}:${s.toFixed(2).padStart(5, '0')}`;
}

class LocalChatStore {
  providers = $state<LocalProviderInfo[]>([]);
  models = $state<UnifiedChatModel[]>([]);
  threads = $state<ChatThreadItem[]>([]);
  activeThreadId = $state<string | null>(null);
  messages = $state<ChatMessageItem[]>([]);

  selectedProviderId = $state<string>('claude_code');
  selectedModelId = $state<string>('sonnet');
  selectedEffort = $state<ChatEffort>('medium');
  selectedMode = $state<ChatMode>('conseil');

  draftText = $state('');
  draftEntities = $state<TcDragEntity[]>([]);
  queuedTurn = $state<{ prompt: string; entities: TcDragEntity[] } | null>(null);
  anchorEnabled = $state(true);

  loading = $state(false);
  refreshingModels = $state(false);
  sending = $state(false);
  streaming = $state(false);
  error = $state<string | null>(null);
  pointerGhost = $state<CanvasPointerDragSnapshot | null>(null);
  focusComposerSeq = $state(0);

  private initialized = false;
  private draftSaveTimer: ReturnType<typeof setTimeout> | null = null;
  private lastLoadedProject = '';

  get activeModel(): UnifiedChatModel | null {
    return (
      this.models.find(
        (m) => m.providerId === this.selectedProviderId && m.modelId === this.selectedModelId,
      ) ??
      this.models.find((m) => m.providerReady) ??
      this.models[0] ??
      null
    );
  }

  get activeThread(): ChatThreadItem | null {
    if (!this.activeThreadId) return null;
    return this.threads.find((t) => t.threadId === this.activeThreadId) ?? null;
  }

  get favoriteModels(): UnifiedChatModel[] {
    return this.models.filter((m) => m.favorite);
  }

  get readyProvidersCount(): number {
    return this.providers.filter((p) => p.ready).length;
  }

  get liveStudioAnchor(): { label: string; payload: Record<string, unknown> } | null {
    const pid = app.activeProject.projectId;
    if (!pid) return null;
    const comp = studio.activeComp;
    const tc = formatTimecodeShort(studio.playheadUs);
    const selectedClip = studio.selectedClip;
    const parts: string[] = [];
    if (comp?.name) parts.push(comp.name);
    else parts.push(app.currentScreenMeta.label);
    if (app.isStudio) parts.push(tc);
    if (selectedClip) parts.push(`clip ${selectedClip.label.slice(0, 18)}`);
    else if (studio.selectedClipIds.length > 1) parts.push(`${studio.selectedClipIds.length} clips`);
    else if (activePlanner.activeStep) parts.push(`étape ${activePlanner.activeStep.orderIndex}`);

    return {
      label: parts.join(' · '),
      payload: {
        projectId: pid,
        projectTitle: app.activeProject.title,
        screen: app.screen,
        studioView: app.isStudio ? app.studioView : null,
        compositionId: comp?.composition_id ?? null,
        compositionName: comp?.name ?? null,
        playheadSec: Number((studio.playheadUs / 1_000_000).toFixed(2)),
        selectedClipIds: studio.selectedClipIds.slice(0, 8),
        selectedClipLabel: selectedClip?.label ?? null,
        activePassageId: textAudio.selectedPassageId,
        activePlanStepKey: activePlanner.activeStep?.stepKey ?? null,
      },
    };
  }

  init(): void {
    if (this.initialized) return;
    this.initialized = true;

    registerChatEntityHandler(
      (entity, opts) => {
        if (opts?.mode) this.selectedMode = opts.mode;
        this.attachEntity(entity);
        if (opts?.promptText && opts.promptText.trim()) {
          const sep = this.draftText.trim().length > 0 ? ' ' : '';
          this.draftText = `${this.draftText}${sep}${opts.promptText.trim()}`;
          this.scheduleDraftSave();
        }
        if (opts?.openPanel !== false) {
          app.openWorkPanelTab('home');
        }
        this.focusComposerSeq += 1;
      },
      () => {
        app.openWorkPanelTab('home');
      },
    );

    subscribeCanvasPointerDrag((snap) => {
      this.pointerGhost = snap;
    });

    bridge.onEvent((event, payload) => {
      if (!event.startsWith('chat.')) return;
      const data = (payload && typeof payload === 'object' ? payload : {}) as Record<string, unknown>;
      const tid = typeof data.threadId === 'string' ? data.threadId : '';
      const mid = typeof data.messageId === 'string' ? data.messageId : '';

      if (event === 'chat.stream.delta' && tid === this.activeThreadId) {
        const msg = this.messages.find((m) => m.messageId === mid);
        if (msg) {
          if (data.replace === true && typeof data.content === 'string') {
            msg.content = data.content;
          } else if (typeof data.delta === 'string') {
            msg.content += data.delta;
          }
        }
        return;
      }

      if (event === 'chat.stream.tool' && tid === this.activeThreadId) {
        const msg = this.messages.find((m) => m.messageId === mid);
        if (msg && data.tool && typeof data.tool === 'object') {
          msg.tools = [...msg.tools, data.tool as ChatToolEvent];
        }
        return;
      }

      if (event === 'chat.stream.done' || event === 'chat.stream.error') {
        if (tid === this.activeThreadId) {
          const msg = this.messages.find((m) => m.messageId === mid);
          if (msg) {
            if (typeof data.content === 'string') msg.content = data.content;
            if (Array.isArray(data.tools)) msg.tools = data.tools as ChatToolEvent[];
            msg.status = (data.status as ChatMessageItem['status']) ?? (event === 'chat.stream.done' ? 'complete' : 'error');
            msg.errorText = typeof data.error === 'string' ? data.error : null;
          }
          this.streaming = false;
          if (event === 'chat.stream.error' && typeof data.error === 'string') {
            this.error = data.error;
          }
          void this.loadThreads(app.activeProject.projectId);
          // Envoie automatiquement le message mis en file si présent et si non annulé.
          if (event === 'chat.stream.done' && this.queuedTurn) {
            const next = this.queuedTurn;
            this.queuedTurn = null;
            void this.sendExplicit(next.prompt, next.entities);
          }
        } else {
          void this.loadThreads(app.activeProject.projectId);
        }
      }
    });

    app.onProjectChanged((nextPid) => {
      this.flushPendingDraftSave();
      this.activeThreadId = null;
      this.messages = [];
      this.draftText = '';
      this.draftEntities = [];
      this.queuedTurn = null;
      this.streaming = false;
      this.error = null;
      void this.loadThreads(nextPid);
    });

    void this.loadStatus();
    if (app.activeProject.projectId) {
      void this.loadThreads(app.activeProject.projectId);
    }
  }

  async loadStatus(): Promise<void> {
    try {
      const res = await bridge.call<StatusPayload>('chat.status');
      this.applyStatusPayload(res);
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async refreshModels(): Promise<void> {
    if (this.refreshingModels) return;
    this.refreshingModels = true;
    this.error = null;
    try {
      const res = await bridge.call<StatusPayload>('chat.models.refresh');
      this.applyStatusPayload(res);
      app.notify('success', 'Liste des abonnements et modèles actualisée.');
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.error = msg;
      app.notify('error', msg);
    } finally {
      this.refreshingModels = false;
    }
  }

  private applyStatusPayload(res: StatusPayload): void {
    this.providers = res.providers ?? [];
    this.models = res.models ?? [];
    const currentExists = this.models.some(
      (m) => m.providerId === this.selectedProviderId && m.modelId === this.selectedModelId,
    );
    if (!currentExists) {
      const preferred =
        this.models.find((m) => m.favorite && m.providerReady) ??
        this.models.find((m) => m.providerReady) ??
        this.models[0];
      if (preferred) {
        this.selectedProviderId = preferred.providerId;
        this.selectedModelId = preferred.modelId;
      }
    }
  }

  selectModel(providerId: string, modelId: string): void {
    this.selectedProviderId = providerId;
    this.selectedModelId = modelId;
  }

  async toggleFavorite(providerId: string, modelId: string): Promise<void> {
    const existing = this.models.find(
      (m) => m.providerId === providerId && m.modelId === modelId,
    );
    const nextFav = !(existing?.favorite ?? false);
    try {
      await bridge.call('chat.models.favorite', {
        providerId,
        modelId,
        favorite: nextFav,
      });
      this.models = this.models.map((m) =>
        m.providerId === providerId && m.modelId === modelId ? { ...m, favorite: nextFav } : m,
      );
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    }
  }

  async loadThreads(projectId = app.activeProject.projectId): Promise<void> {
    const pid = projectId.trim();
    this.lastLoadedProject = pid;
    this.loading = true;
    try {
      const res = await bridge.call<{ threads: ChatThreadItem[] }>('chat.threads.list', {
        projectId: pid || undefined,
      });
      if (this.lastLoadedProject !== pid) return;
      this.threads = res.threads ?? [];
      if (this.activeThreadId && !this.threads.some((t) => t.threadId === this.activeThreadId)) {
        this.activeThreadId = null;
        this.messages = [];
      }
      if (!this.activeThreadId && this.threads.length > 0) {
        await this.selectThread(this.threads[0].threadId);
      }
    } catch {
      // non bloquant
    } finally {
      this.loading = false;
    }
  }

  async selectThread(threadId: string): Promise<void> {
    this.flushPendingDraftSave();
    this.error = null;
    try {
      const res = await bridge.call<{
        running: boolean;
        thread: ChatThreadItem;
        messages: ChatMessageItem[];
      }>('chat.threads.get', { threadId });
      this.activeThreadId = res.thread.threadId;
      this.messages = res.messages ?? [];
      this.streaming = Boolean(res.running);
      this.selectedProviderId = res.thread.providerId;
      this.selectedModelId = res.thread.modelId;
      this.selectedEffort = (res.thread.effort as ChatEffort) || 'medium';
      this.selectedMode = res.thread.mode === 'studio' ? 'studio' : 'conseil';
      this.draftText = res.thread.draftText ?? '';
      this.draftEntities = Array.isArray(res.thread.draftEntities) ? res.thread.draftEntities : [];
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async createNewThread(): Promise<void> {
    this.flushPendingDraftSave();
    this.error = null;
    try {
      const res = await bridge.call<{ thread: ChatThreadItem }>('chat.threads.create', {
        projectId: app.activeProject.projectId,
        providerId: this.selectedProviderId,
        modelId: this.selectedModelId,
        effort: this.selectedEffort,
        mode: this.selectedMode,
      });
      this.threads = [res.thread, ...this.threads];
      this.activeThreadId = res.thread.threadId;
      this.messages = [];
      this.draftText = '';
      this.draftEntities = [];
      this.queuedTurn = null;
      this.streaming = false;
      this.focusComposerSeq += 1;
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
    }
  }

  async deleteThread(threadId: string): Promise<void> {
    if (this.activeThreadId === threadId && this.draftSaveTimer !== null) {
      clearTimeout(this.draftSaveTimer);
      this.draftSaveTimer = null;
    }
    try {
      await bridge.call('chat.threads.delete', { threadId });
      this.threads = this.threads.filter((t) => t.threadId !== threadId);
      if (this.activeThreadId === threadId) {
        this.activeThreadId = null;
        this.messages = [];
        this.draftText = '';
        this.draftEntities = [];
        if (this.threads.length > 0) {
          await this.selectThread(this.threads[0].threadId);
        }
      }
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    }
  }

  attachEntity(entity: TcDragEntity, insertAt?: number): void {
    const exists = this.draftEntities.some(
      (e) => e.kind === entity.kind && e.id === entity.id,
    );
    if (!exists) {
      this.draftEntities = [...this.draftEntities, entity];
    }
    if (!this.draftText.includes(entity.token)) {
      if (typeof insertAt === 'number' && insertAt >= 0 && insertAt <= this.draftText.length) {
        const before = this.draftText.slice(0, insertAt);
        const after = this.draftText.slice(insertAt);
        const padL = before.length > 0 && !/\s$/.test(before) ? ' ' : '';
        const padR = after.length > 0 && !/^\s/.test(after) ? ' ' : ' ';
        this.draftText = `${before}${padL}${entity.token}${padR}${after}`;
      } else {
        const sep = this.draftText.length > 0 && !/\s$/.test(this.draftText) ? ' ' : '';
        this.draftText = `${this.draftText}${sep}${entity.token} `;
      }
    }
    this.scheduleDraftSave();
  }

  removeEntity(kind: string, id: string): void {
    const target = this.draftEntities.find((e) => e.kind === kind && e.id === id);
    this.draftEntities = this.draftEntities.filter((e) => !(e.kind === kind && e.id === id));
    if (target) {
      this.draftText = this.draftText
        .replace(target.token, '')
        .replace(/\s{2,}/g, ' ')
        .trimStart();
    }
    this.scheduleDraftSave();
  }

  setDraftText(next: string): void {
    this.draftText = next;
    // Synchronisation bidirectionnelle : supprimer un jeton `[@...]` retire la puce associée.
    if (this.draftEntities.length > 0) {
      const kept = this.draftEntities.filter((e) => next.includes(e.token));
      if (kept.length !== this.draftEntities.length) {
        this.draftEntities = kept;
      }
    }
    this.scheduleDraftSave();
  }

  private flushPendingDraftSave(): void {
    if (this.draftSaveTimer === null) return;
    clearTimeout(this.draftSaveTimer);
    this.draftSaveTimer = null;
    const tid = this.activeThreadId;
    if (!tid) return;
    const draftText = this.draftText;
    const draftEntities = [...this.draftEntities];
    void bridge
      .call('chat.threads.save_draft', {
        threadId: tid,
        draftText,
        draftEntities,
      })
      .catch(() => undefined);
  }

  private scheduleDraftSave(): void {
    const tid = this.activeThreadId;
    if (!tid) return;
    if (this.draftSaveTimer !== null) clearTimeout(this.draftSaveTimer);
    this.draftSaveTimer = setTimeout(() => {
      this.draftSaveTimer = null;
      if (this.activeThreadId !== tid) return;
      void bridge
        .call('chat.threads.save_draft', {
          threadId: tid,
          draftText: this.draftText,
          draftEntities: this.draftEntities,
        })
        .catch(() => undefined);
    }, 450);
  }

  async sendCurrentDraft(): Promise<void> {
    const prompt = this.draftText.trim();
    if (!prompt) return;
    const entities = [...this.draftEntities];

    if (this.streaming) {
      this.queuedTurn = { prompt, entities };
      this.draftText = '';
      this.draftEntities = [];
      app.notify('info', 'Message mis en file : il partira dès la fin de cette réponse.');
      return;
    }

    this.draftText = '';
    this.draftEntities = [];
    await this.sendExplicit(prompt, entities);
  }

  private async sendExplicit(prompt: string, entities: TcDragEntity[]): Promise<void> {
    const model = this.activeModel;
    const providerId = model?.providerId ?? this.selectedProviderId;
    const modelId = model?.modelId ?? this.selectedModelId;
    this.sending = true;
    this.error = null;
    try {
      const anchor = this.anchorEnabled ? this.liveStudioAnchor?.payload ?? null : null;
      const res = await bridge.call<{
        threadId: string;
        userMessage: ChatMessageItem;
        assistantMessage: ChatMessageItem;
      }>('chat.send', {
        projectId: app.activeProject.projectId,
        threadId: this.activeThreadId ?? undefined,
        prompt,
        providerId,
        modelId,
        effort: this.selectedEffort,
        mode: this.selectedMode,
        entities,
        studioContext: anchor,
      });
      this.activeThreadId = res.threadId;
      this.messages = [...this.messages, res.userMessage, res.assistantMessage];
      this.streaming = true;
      void this.loadThreads(app.activeProject.projectId);
    } catch (err) {
      this.error = err instanceof Error ? err.message : String(err);
      this.draftText = prompt;
      this.draftEntities = entities;
    } finally {
      this.sending = false;
    }
  }

  async cancelActiveTurn(): Promise<void> {
    if (!this.activeThreadId) return;
    try {
      await bridge.call('chat.cancel', { threadId: this.activeThreadId });
      this.streaming = false;
      this.queuedTurn = null;
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : String(err));
    }
  }

  /** Raccourci `Ctrl+Maj+J` : envoie la sélection active du Studio directement au Chat. */
  sendActiveStudioSelectionToChat(): void {
    const comp = studio.activeComp;
    if (studio.selectedClip) {
      const c = studio.selectedClip;
      this.attachEntity(
        createDragEntity({
          kind: 'clip',
          id: c.clipId,
          label: `${c.label} (${formatTimecodeShort(c.startUs)})`,
          detail: `${c.kind} · ${formatTimecodeShort(c.startUs)}–${formatTimecodeShort(c.startUs + c.durationUs)}`,
          startUs: c.startUs,
          endUs: c.startUs + c.durationUs,
          projectId: app.activeProject.projectId,
          compositionId: comp?.composition_id,
        }),
      );

    } else if (textAudio.selectedPassage) {
      const p = textAudio.selectedPassage;
      this.attachEntity(
        createDragEntity({
          kind: 'script_passage',
          id: p.passage_id,
          label: p.text.slice(0, 32) || 'Passage',
          detail: p.text.slice(0, 120),
          startUs: p.start_us,
          endUs: p.end_us,
          projectId: app.activeProject.projectId,
          compositionId: comp?.composition_id,
        }),
      );
    } else {
      const tc = formatTimecodeShort(studio.playheadUs);
      this.attachEntity(
        createDragEntity({
          kind: 'time_range',
          id: `t${Math.round(studio.playheadUs / 1000)}`,
          label: `Instant ${tc}`,
          startUs: studio.playheadUs,
          endUs: studio.playheadUs,
          projectId: app.activeProject.projectId,
          compositionId: comp?.composition_id,
        }),
      );
    }
    app.openWorkPanelTab('home');
    this.focusComposerSeq += 1;
  }

  jumpToTimecodeSec(sec: number): void {
    const us = Math.max(0, Math.round(sec * 1_000_000));
    if (!app.isStudio) app.openScreen('editing_studio');
    studio.seek(us);
  }

  revealClipById(clipId: string): void {
    const found = studio.allClips.find((c) => c.clipId === clipId);
    if (!found) return;
    if (!app.isStudio) app.openScreen('editing_studio');
    studio.selectClip(found.clipId);
    studio.seek(found.startUs);
  }
}

export const localChat = new LocalChatStore();
