import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import type { ComparisonShareReceipt, ReferenceMediaCandidate } from './types';

export interface ReferenceSlotState {
  source: ReferenceMediaCandidate | null;
  playheadUs: number;
  playing: boolean;
  armedForGroup: boolean;
  muted: boolean;
  loopInUs: number | null;
  loopOutUs: number | null;
  loopEnabled: boolean;
  loading: boolean;
  error: string | null;
  video: HTMLVideoElement | null;
  youtubeSeekNonce: number;
}

class ComparisonState {
  visibleCount = $state(1);
  focusedSlot = $state<number | null>(null);
  splitRatio = $state(0.45);
  timelineHeight = $state(238);

  catalog = $state<ReferenceMediaCandidate[]>([]);
  top3ReferenceIds = $state<string[]>([]);
  catalogLoading = $state(false);
  catalogError = $state<string | null>(null);
  importingSlot = $state<number | null>(null);

  montageArmed = $state(false);
  muteMontageOnExampleAudio = $state(false);
  sharingBusy = $state(false);
  shareReceipt = $state<ComparisonShareReceipt | null>(null);
  shareError = $state<string | null>(null);

  private loadedProjectId = '';

  slots = $state<ReferenceSlotState[]>([
    this.emptySlot(),
    this.emptySlot(),
    this.emptySlot(),
    this.emptySlot(),
  ]);

  private emptySlot(): ReferenceSlotState {
    return {
      source: null,
      playheadUs: 0,
      playing: false,
      armedForGroup: false,
      muted: true,
      loopInUs: null,
      loopOutUs: null,
      loopEnabled: false,
      loading: false,
      error: null,
      video: null,
      youtubeSeekNonce: 0,
    };
  }

  get activeSlotIndices(): number[] {
    if (this.focusedSlot !== null && this.focusedSlot >= 0 && this.focusedSlot < this.visibleCount) {
      return [this.focusedSlot];
    }
    return Array.from({ length: this.visibleCount }, (_, index) => index);
  }

  get activeSlots(): ReferenceSlotState[] {
    return this.activeSlotIndices.map((index) => this.slots[index]);
  }

  get visibleSlots(): ReferenceSlotState[] {
    return this.slots.slice(0, this.visibleCount);
  }

  get anyLoaded(): boolean {
    return this.activeSlots.some((slot) => slot.source !== null);
  }

  get anyLocalLoaded(): boolean {
    return this.activeSlots.some(
      (slot) =>
        slot.source !== null &&
        slot.source.sourceType !== 'youtube' &&
        Boolean(slot.source.sha256?.trim()),
    );
  }

  get anyArmed(): boolean {
    return (
      (this.montageArmed && studio.activeComp !== null) ||
      this.activeSlots.some((slot) => slot.armedForGroup && slot.source !== null)
    );
  }

  get anyArmedPlaying(): boolean {
    return (
      (this.montageArmed && studio.playing) ||
      this.activeSlots.some((slot) => slot.armedForGroup && slot.playing)
    );
  }

  get allPlaying(): boolean {
    return studio.playing || this.activeSlots.some((slot) => slot.playing);
  }

  get canPlayAll(): boolean {
    return this.anyLoaded || studio.activeComp !== null;
  }

  isLoopValid(index: number): boolean {
    const slot = this.slots[index];
    if (!slot) return false;
    return slot.loopInUs !== null && slot.loopOutUs !== null && slot.loopOutUs > slot.loopInUs;
  }

  private resetForProjectSwitch(): void {
    for (let index = 0; index < this.slots.length; index += 1) {
      this.slots[index].video?.pause();
    }
    this.slots = [this.emptySlot(), this.emptySlot(), this.emptySlot(), this.emptySlot()];
    this.focusedSlot = null;
    this.shareReceipt = null;
    this.shareError = null;
    this.catalogError = null;
    this.syncAudioMuteState();
  }

  async refreshCatalog(): Promise<void> {
    const projectId = app.activeProject.projectId;
    if (projectId !== this.loadedProjectId) {
      this.loadedProjectId = projectId;
      this.resetForProjectSwitch();
    }
    if (!projectId) {
      this.catalog = [];
      return;
    }
    this.catalogLoading = true;
    this.catalogError = null;
    try {
      const result = await bridge.call<{ candidates: ReferenceMediaCandidate[] }>(
        'studio.comparison.catalog',
        {
          projectId,
          compositionId: studio.activeCompId || undefined,
        },
      );
      if (app.activeProject.projectId === projectId) {
        this.catalog = result.candidates ?? [];
        this.top3ReferenceIds =
          (result as { top3ReferenceIds?: string[] }).top3ReferenceIds ?? [];
      }
    } catch (error) {
      if (app.activeProject.projectId === projectId) {
        this.catalogError = error instanceof Error ? error.message : String(error);
      }
    } finally {
      this.catalogLoading = false;
    }
  }

  loadTop3NicheReferences(): void {
    const ids = this.top3ReferenceIds;
    if (!ids.length) return;
    let loaded = 0;
    for (let i = 0; i < Math.min(3, ids.length); i++) {
      const candidate = this.catalog.find((c) => c.id === ids[i]);
      if (candidate) {
        this.setSlotSource(i, candidate);
        loaded += 1;
      }
    }
    if (loaded > 0) {
      this.visibleCount = Math.max(this.visibleCount, Math.min(3, loaded));
      this.focusedSlot = null;
    }
  }

  setVisibleCount(count: number): void {
    this.visibleCount = Math.max(1, Math.min(4, count));
    if (this.focusedSlot !== null && this.focusedSlot >= this.visibleCount) {
      this.focusedSlot = null;
    }
    for (let index = this.visibleCount; index < 4; index += 1) {
      this.pauseSlot(index);
      this.slots[index].armedForGroup = false;
    }
    this.syncAudioMuteState();
  }

  setFocusedSlot(index: number | null): void {
    this.focusedSlot = index;
    this.slots.forEach((slot, slotIndex) => {
      if (index !== null && slotIndex !== index) {
        this.pauseSlot(slotIndex);
        slot.armedForGroup = false;
      }
    });
    this.syncAudioMuteState();
  }

  setSlotSource(index: number, source: ReferenceMediaCandidate): void {
    if (index < 0 || index >= 4) return;
    const slot = this.slots[index];
    slot.video?.pause();
    slot.source = source;
    slot.playheadUs = 0;
    slot.playing = false;
    slot.loopInUs = null;
    slot.loopOutUs = null;
    slot.loopEnabled = false;
    slot.loading = false;
    slot.error = null;
    if (slot.video) {
      try {
        slot.video.currentTime = 0;
      } catch {
        // ignore if metadata not yet loaded
      }
    }
    this.syncAudioMuteState();
  }

  async pickImportSlot(index: number): Promise<void> {
    this.importingSlot = index;
    this.catalogError = null;
    try {
      const result = await bridge.call<{
        candidate: ReferenceMediaCandidate;
        candidates: ReferenceMediaCandidate[];
        top3ReferenceIds?: string[];
      }>('studio.comparison.pick_import', {
        projectId: app.activeProject.projectId,
        compositionId: studio.activeCompId || undefined,
        slotNumber: index + 1,
      });
      this.setSlotSource(index, result.candidate);
      this.catalog = result.candidates ?? [];
      const top3 = (result as { top3ReferenceIds?: string[] }).top3ReferenceIds;
      if (top3) {
        this.top3ReferenceIds = top3;
      }
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      if (!message.toLowerCase().includes('annulé')) {
        this.catalogError = message;
      }
    } finally {
      this.importingSlot = null;
    }
  }

  toggleSlotAudioSolo(index: number): void {
    const slot = this.slots[index];
    if (!slot) return;
    const nextMuted = !slot.muted;
    if (!nextMuted) {
      this.slots.forEach((other, otherIndex) => {
        if (otherIndex !== index) {
          other.muted = true;
          if (other.video) other.video.muted = true;
        }
      });
    }
    slot.muted = nextMuted;
    if (slot.video) slot.video.muted = nextMuted;
    this.syncAudioMuteState();
  }

  syncAudioMuteState(): void {
    const anyActiveUnmuted = this.activeSlots.some(
      (slot) => slot.playing && !slot.muted,
    );
    studio.montageSoloMuted = this.muteMontageOnExampleAudio && anyActiveUnmuted;
  }

  async playPauseArmed(): Promise<void> {
    if (!this.anyArmed) return;
    const shouldPause = this.anyArmedPlaying;
    if (this.montageArmed && studio.activeComp) {
      if (shouldPause) studio.pause();
      else studio.play();
    }
    for (const index of this.activeSlotIndices) {
      const slot = this.slots[index];
      if (!slot.armedForGroup || !slot.source) continue;
      if (shouldPause) this.pauseSlot(index);
      else await this.playSlot(index);
    }
    this.syncAudioMuteState();
  }

  async playSlot(index: number): Promise<void> {
    const slot = this.slots[index];
    if (!slot || !slot.source) return;
    if (slot.source.sourceType === 'youtube') {
      slot.error = null;
      slot.playing = true;
      this.syncAudioMuteState();
      return;
    }
    if (!slot.video) return;
    slot.error = null;
    const loopValid = this.isLoopValid(index);
    if (
      slot.loopEnabled &&
      loopValid &&
      (slot.playheadUs < slot.loopInUs! || slot.playheadUs >= slot.loopOutUs!)
    ) {
      slot.playheadUs = slot.loopInUs!;
      try {
        slot.video.currentTime = slot.loopInUs! / 1_000_000;
      } catch {
        // ignore
      }
    } else if (
      slot.video.ended ||
      (slot.source.durationUs > 0 && slot.playheadUs >= slot.source.durationUs - 50_000)
    ) {
      slot.playheadUs = 0;
      try {
        slot.video.currentTime = 0;
      } catch {
        // ignore
      }
    }
    slot.video.muted = slot.muted;
    slot.playing = true;
    this.syncAudioMuteState();
    const playPromise = slot.video.play();
    if (playPromise) {
      playPromise.catch((error) => {
        slot.error = error instanceof Error ? error.message : String(error);
        slot.playing = false;
        this.syncAudioMuteState();
      });
    }
  }

  pauseSlot(index: number): void {
    const slot = this.slots[index];
    if (!slot) return;
    slot.playing = false;
    slot.video?.pause();
    this.syncAudioMuteState();
  }

  async playAllLoaded(): Promise<void> {
    if (studio.activeComp) studio.play();
    for (const index of this.activeSlotIndices) {
      if (this.slots[index].source) await this.playSlot(index);
    }
    this.syncAudioMuteState();
  }

  pauseAll(): void {
    studio.pause();
    for (let index = 0; index < 4; index += 1) {
      this.pauseSlot(index);
    }
    this.syncAudioMuteState();
  }

  deactivateView(): void {
    for (let index = 0; index < 4; index += 1) {
      const slot = this.slots[index];
      slot.playing = false;
      slot.video?.pause();
    }
    studio.montageSoloMuted = false;
  }

  stepSlotFrames(index: number, delta: number): void {
    const slot = this.slots[index];
    if (!slot || !slot.source) return;
    if (slot.playing) this.pauseSlot(index);
    const frameUs = Math.round((1_000_000 * Math.max(1, slot.source.fpsDen)) / Math.max(1, slot.source.fpsNum));
    const next = Math.max(0, Math.min(slot.source.durationUs, slot.playheadUs + delta * frameUs));
    slot.playheadUs = next;
    if (slot.source.sourceType === 'youtube') {
      slot.youtubeSeekNonce += 1;
    }
    if (slot.video) {
      try {
        slot.video.currentTime = next / 1_000_000;
      } catch {
        // ignore
      }
    }
  }

  stepArmedFrames(delta: number): void {
    if (this.montageArmed && studio.activeComp) {
      studio.stepFrame(delta);
    }
    for (const index of this.activeSlotIndices) {
      const slot = this.slots[index];
      if (slot.armedForGroup && slot.source) {
        this.stepSlotFrames(index, delta);
      }
    }
  }

  setLoopIn(index: number): void {
    const slot = this.slots[index];
    if (!slot) return;
    slot.loopInUs = slot.playheadUs;
    if (slot.loopOutUs !== null && slot.loopOutUs <= slot.loopInUs) {
      slot.loopEnabled = false;
    }
  }

  setLoopOut(index: number): void {
    const slot = this.slots[index];
    if (!slot) return;
    slot.loopOutUs = slot.playheadUs;
    if (slot.loopInUs !== null && slot.loopOutUs <= slot.loopInUs) {
      slot.loopEnabled = false;
    }
  }

  toggleLoopEnabled(index: number): void {
    const slot = this.slots[index];
    if (!slot) return;
    if (!this.isLoopValid(index)) {
      slot.loopEnabled = false;
      return;
    }
    slot.loopEnabled = !slot.loopEnabled;
  }

  async shareComparison(onlySlot?: number): Promise<void> {
    this.sharingBusy = true;
    this.shareError = null;
    try {
      const capture = await studio.capturePreviewPng();
      if (!capture) throw new Error('La capture du lecteur Montage est indisponible.');
      const candidateSlots = this.activeSlotIndices.map((index) => ({
        slot: this.slots[index],
        index,
      }));
      const isCapturableLocal = (slot: ReferenceSlotState): boolean =>
        slot.source !== null &&
        slot.source.sourceType !== 'youtube' &&
        Boolean(slot.source.sha256?.trim());
      const anyActiveArmedLocal = candidateSlots.some(
        ({ slot }) => slot.armedForGroup && isCapturableLocal(slot),
      );
      const targets = candidateSlots
        .filter(({ slot, index }) => {
          if (!isCapturableLocal(slot)) return false;
          if (onlySlot !== undefined) return onlySlot === index;
          return !anyActiveArmedLocal || slot.armedForGroup;
        })
        .map(({ slot, index }) => ({
          slotNumber: index + 1,
          label: slot.source!.label,
          path: slot.source!.path,
          sha256: slot.source!.sha256,
          timestampUs: slot.playheadUs,
          durationUs: slot.source!.durationUs,
          width: slot.source!.width,
          height: slot.source!.height,
          fpsNum: slot.source!.fpsNum,
          fpsDen: slot.source!.fpsDen,
          loopInUs: slot.loopEnabled && this.isLoopValid(index) ? slot.loopInUs : null,
          loopOutUs: slot.loopEnabled && this.isLoopValid(index) ? slot.loopOutUs : null,
        }));
      if (targets.length === 0) {
        throw new Error(
          'Capturer A/B exige au moins une vidéo locale (les liens YouTube ne fournissent pas de frame locale).',
        );
      }
      const result = await bridge.call<ComparisonShareReceipt>('studio.comparison.share', {
        projectId: app.activeProject.projectId,
        projectTitle: app.activeProject.title,
        compositionId: studio.activeCompId,
        playheadUs: studio.playheadUs,
        montageFramePngBase64: capture,
        examples: targets,
      });
      this.shareReceipt = result;
      await navigator.clipboard?.writeText(result.clipboardText).catch(() => undefined);
    } catch (error) {
      this.shareError = error instanceof Error ? error.message : String(error);
    } finally {
      this.sharingBusy = false;
    }
  }
}

export const comparison = new ComparisonState();
