/**
 * Store Svelte 5 de la Vue 4 — Atelier « Texte » (`text_audio_workshop`).
 *
 * Porte l'état UI local de `EditingStudioUiState` (`egui`) et délègue toutes les
 * mutations au pont RPC `studio.text_audio.*` (`src/ui_bridge/studio_text_audio.rs`).
 * Le cœur métier (passages, traitements, projection script ↔ timeline, diagnostics)
 * n'est jamais recalculé ici.
 */

import { bridge } from './ipc';
import { app } from './state.svelte';
import { studio } from './studio.svelte';
import { workspaceLeases } from './workspaceLeases.svelte';
import type {
  CapcutCaptionStatus,
  PassageReviewState,
  ScriptPassage,
  TextAudioEdit,
  TextAudioLeftTab,
  TextAudioResponse,
  TextAudioStatePayload,
  TextRecipe,
  TextTreatment,
  TextAnimationTarget,
} from './textAudioTypes';

const SCRIPT_WIDTH_KEY = 'tc_ui_v2_text_audio_script_width';
const INSPECTOR_WIDTH_KEY = 'tc_ui_v2_text_audio_inspector_width';
const TIMELINE_HEIGHT_KEY = 'tc_ui_v2_text_audio_timeline_height';
const LEFT_TAB_KEY = 'tc_ui_v2_text_audio_left_tab';

/** Contrats de largeur / hauteur de la Vue 4 (`panel_resize.rs`). */
export const TEXT_AUDIO_LAYOUT = {
  scriptMin: 240,
  scriptMinWithSkills: 260,
  scriptMax: 720,
  inspectorMin: 260,
  inspectorMax: 720,
  previewMin: 220,
  splitter: 8,
  scriptRatio: 0.34,
  inspectorRatio: 0.31,
  compactBelow: 920,
  timelineMin: 248,
  timelineInitialMax: 340,
  timelineMax: 520,
  timelineRatio: 0.42,
  snappingPx: 10,
  zoomMin: 0.1,
  zoomMax: 64,
  dropPreviewSeconds: 3,
} as const;

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function readStoredNumber(key: string): number | null {
  if (typeof window === 'undefined') return null;
  const raw = window.localStorage.getItem(key);
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

function readStoredTab(): TextAudioLeftTab {
  if (typeof window === 'undefined') return 'script';
  const raw = window.localStorage.getItem(LEFT_TAB_KEY);
  return raw === 'text' || raw === 'captions' || raw === 'skills'
    ? raw
    : raw === 'library'
      ? 'script'
      : 'script';
}

export interface TextAudioWidths {
  script: number;
  inspector: number;
  compact: boolean;
  columnsFit: boolean;
}

export function resolveTextAudioWidths(
  availableWidth: number,
  scriptMinWidth: number,
  scriptOverride: number | null,
  inspectorOverride: number | null,
): TextAudioWidths {
  const layout = TEXT_AUDIO_LAYOUT;
  const width = Math.max(0, availableWidth);
  const minNeeded = scriptMinWidth + layout.inspectorMin + layout.previewMin + layout.splitter * 2;
  if (width < minNeeded) {
    return {
      script: Math.min(width * layout.scriptRatio, layout.scriptMax),
      inspector: Math.min(width * layout.inspectorRatio, layout.inspectorMax),
      compact: width < layout.compactBelow,
      columnsFit: false,
    };
  }
  const maximumScript = clamp(
    width - layout.inspectorMin - layout.splitter * 2 - layout.previewMin,
    scriptMinWidth,
    layout.scriptMax,
  );
  const automaticScript = Math.min(
    clamp(width * layout.scriptRatio, scriptMinWidth, layout.scriptMax),
    maximumScript,
  );
  const script = clamp(scriptOverride ?? automaticScript, scriptMinWidth, maximumScript);

  const maximumInspector = clamp(
    width - script - layout.splitter * 2 - layout.previewMin,
    layout.inspectorMin,
    layout.inspectorMax,
  );
  const automaticInspector = Math.min(
    clamp(width * layout.inspectorRatio, layout.inspectorMin, layout.inspectorMax),
    maximumInspector,
  );
  const inspector = clamp(
    inspectorOverride ?? automaticInspector,
    layout.inspectorMin,
    maximumInspector,
  );
  return { script, inspector, compact: width < layout.compactBelow, columnsFit: true };
}

export function resolveTimelineHeight(availableHeight: number, override: number | null): number {
  const layout = TEXT_AUDIO_LAYOUT;
  if (override !== null) return clamp(override, layout.timelineMin, layout.timelineMax);
  const initial = clamp(
    availableHeight * layout.timelineRatio,
    layout.timelineMin,
    layout.timelineInitialMax,
  );
  return clamp(initial, layout.timelineMin, layout.timelineMax);
}

export function nextReviewState(state: PassageReviewState): PassageReviewState {
  switch (state) {
    case 'to_prepare':
      return 'in_progress';
    case 'in_progress':
      return 'needs_review';
    case 'needs_review':
      return 'reviewed';
    case 'reviewed':
      return 'to_prepare';
  }
}

export function formatSeconds(us: number): string {
  return (us / 1_000_000).toFixed(2);
}

export function formatClock(us: number): string {
  const total = Math.max(0, us) / 1_000_000;
  const minutes = Math.floor(total / 60);
  const seconds = total - minutes * 60;
  return `${String(minutes).padStart(2, '0')}:${seconds.toFixed(2).padStart(5, '0')}`;
}

export class TextAudioStore {
  state = $state<TextAudioStatePayload | null>(null);
  loading = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);

  leftTab = $state<TextAudioLeftTab>(readStoredTab());
  compactPane = $state<'script' | 'preview' | 'inspector'>('script');

  scriptWidthOverride = $state<number | null>(readStoredNumber(SCRIPT_WIDTH_KEY));
  inspectorWidthOverride = $state<number | null>(readStoredNumber(INSPECTOR_WIDTH_KEY));
  timelineHeightOverride = $state<number | null>(readStoredNumber(TIMELINE_HEIGHT_KEY));

  selectedPassageId = $state<string | null>(null);
  selectedTokenId = $state<string | null>(null);
  scriptFocusClipId = $state<string | null>(null);
  revealClipId = $state<string | null>(null);

  shortcutsHelpExpanded = $state(false);
  timelineZoom = $state(1);
  newReviewDraft = $state('');

  treatmentDraft = $state<TextTreatment | null>(null);
  treatmentDirty = $state(false);

  selectedRecipe = $state<TextRecipe>('word_reveal');
  recipeDurationFrames = $state(18);
  selectedTarget = $state<TextAnimationTarget>('block');
  keyframeEditorOpen = $state(false);

  capcut = $state<CapcutCaptionStatus | null>(null);
  capcutLoading = $state(false);

  scriptDraft = $state('');
  scriptSyncPending = $state(false);
  private scriptDraftCompositionId = '';
  private scriptApplyTimer: number | null = null;
  private initialized = false;
  private initializedKey = $state('');

  get dataInitialized(): boolean {
    const key = `${app.activeProject.projectId}::${studio.activeCompId}`;
    return Boolean(this.state && this.state.compositionId === studio.activeCompId) || (key !== '::' && this.initializedKey === key);
  }

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    bridge.onEvent((event, payload) => {
      if (event !== 'studio.composition.updated') return;
      const ev = payload as { projectId?: string } | null;
      if (
        ev?.projectId === app.activeProject.projectId &&
        app.isStudio &&
        app.studioView === 'text_audio_workshop' &&
        !this.busy &&
        !this.scriptSyncPending &&
        !studio.timelineDragActive
      ) {
        void this.refresh();
      }
    });
    app.onProjectChanged(() => {
      void this.flushScriptDraft();
      this.state = null;
      this.selectedPassageId = null;
      void this.refresh();
    });
    if (app.activeProject.projectId) void this.refresh();
  }

  get textAudio() {
    return this.state?.textAudio ?? null;
  }

  get passages(): ScriptPassage[] {
    return this.state?.textAudio.passages ?? [];
  }

  get diagnostics() {
    return this.state?.diagnostics ?? [];
  }

  get rows() {
    return this.state?.timelineRows ?? [];
  }

  get catalog() {
    return this.state?.creativeCatalog ?? null;
  }

  get composition() {
    return studio.activeComp;
  }

  get selectedPassage(): ScriptPassage | null {
    if (!this.selectedPassageId) return null;
    return this.passages.find((passage) => passage.passage_id === this.selectedPassageId) ?? null;
  }

  get selectedTextClip() {
    const composition = this.composition;
    const clipId = this.selectedClipId;
    if (!composition || !clipId) return null;
    return composition.text_clips.find((clip) => clip.clip_id === clipId) ?? null;
  }

  get selectedClipId(): string | null {
    const composition = this.composition;
    if (!composition) return null;
    if (studio.selectedClipId && composition.text_clips.some((c) => c.clip_id === studio.selectedClipId)) {
      return studio.selectedClipId;
    }
    return this.scriptFocusClipId;
  }

  get treatment(): TextTreatment | null {
    const clipId = this.selectedClipId;
    if (!clipId) return null;
    return this.textAudio?.treatments.find((item) => item.clip_id === clipId) ?? null;
  }

  get animations() {
    const clipId = this.selectedClipId;
    if (!clipId) return [];
    return (this.textAudio?.animations ?? []).filter((item) => item.clip_id === clipId);
  }

  get decorations() {
    const clipId = this.selectedClipId;
    if (!clipId) return [];
    return (this.textAudio?.decorations ?? []).filter((item) => item.clip_id === clipId);
  }

  get reviewRecords() {
    const passageId = this.selectedPassageId;
    const records = this.textAudio?.reviews ?? [];
    if (!passageId) return records;
    return records.filter((record) => record.passage_id === passageId);
  }

  get selectedDiagnostics() {
    const passage = this.selectedPassage;
    const clipIds = new Set<string>(passage?.linked_clip_ids ?? []);
    const current = this.selectedClipId;
    if (current) clipIds.add(current);
    if (clipIds.size === 0) return this.diagnostics;
    return this.diagnostics.filter((diagnostic) =>
      (diagnostic.clip_ids ?? []).some((clipId) => clipIds.has(clipId)),
    );
  }

  get canAddReview(): boolean {
    const revision = this.state?.revision ?? 0;
    return revision > 0 && !studio.dirty && !studio.saving && this.newReviewDraft.trim().length > 0;
  }

  get reviewBlockedReason(): string | null {
    if ((this.state?.revision ?? 0) === 0) {
      return 'Enregistre une révision du montage avant d’ajouter une observation.';
    }
    if (studio.dirty || studio.saving) {
      return 'Enregistre le montage avant d’ajouter une observation de revue.';
    }
    return null;
  }

  get wordsCount(): number {
    const source = this.scriptText.trim() || (this.state?.projection.text ?? '');
    return source
      .split(/\s+/)
      .filter((word) => word.length > 0).length;
  }

  get scriptText(): string {
    if (this.scriptDraftCompositionId !== (this.state?.compositionId ?? '')) {
      return this.textAudio?.script ?? '';
    }
    return this.scriptDraft;
  }

  setLeftTab(tab: TextAudioLeftTab): void {
    this.leftTab = tab;
    if (typeof window !== 'undefined') window.localStorage.setItem(LEFT_TAB_KEY, tab);
  }

  setColumnWidths(script: number | null, inspector: number | null): void {
    this.scriptWidthOverride = script;
    this.inspectorWidthOverride = inspector;
    if (typeof window === 'undefined') return;
    if (script === null) window.localStorage.removeItem(SCRIPT_WIDTH_KEY);
    else window.localStorage.setItem(SCRIPT_WIDTH_KEY, String(Math.round(script)));
    if (inspector === null) window.localStorage.removeItem(INSPECTOR_WIDTH_KEY);
    else window.localStorage.setItem(INSPECTOR_WIDTH_KEY, String(Math.round(inspector)));
  }

  setTimelineHeight(height: number | null): void {
    this.timelineHeightOverride = height;
    if (typeof window === 'undefined') return;
    if (height === null) window.localStorage.removeItem(TIMELINE_HEIGHT_KEY);
    else window.localStorage.setItem(TIMELINE_HEIGHT_KEY, String(Math.round(height)));
  }

  setZoom(zoom: number): void {
    this.timelineZoom = clamp(zoom, TEXT_AUDIO_LAYOUT.zoomMin, TEXT_AUDIO_LAYOUT.zoomMax);
  }

  selectPassage(passageId: string | null): void {
    this.selectedPassageId = passageId;
    this.selectedTokenId = null;
    const passage = this.passages.find((item) => item.passage_id === passageId);
    const clipId = passage?.linked_clip_ids[0] ?? null;
    if (clipId) {
      this.scriptFocusClipId = clipId;
      studio.selectClip(clipId);
    }
    this.syncTreatmentDraft();
  }

  selectToken(tokenId: string | null): void {
    this.selectedTokenId = tokenId;
  }

  focusClip(clipId: string): void {
    this.scriptFocusClipId = clipId;
    studio.selectClip(clipId);
    const passage = this.passages.find((item) => item.linked_clip_ids.includes(clipId));
    this.selectedPassageId = passage?.passage_id ?? null;
    this.syncTreatmentDraft();
  }

  seek(us: number): void {
    studio.playheadUs = Math.max(0, Math.round(us));
  }

  focusScriptOffset(offset: number): void {
    const segments = this.state?.projection.segments ?? [];
    const segment = segments.find(
      (candidate) => offset >= candidate.charStart && offset <= candidate.charEnd,
    );
    if (!segment || segment.kind !== 'text_clip') return;
    this.focusClip(segment.clipId);
    this.seek(segment.startUs);
  }

  syncTreatmentDraft(): void {
    const treatment = this.treatment;
    this.treatmentDraft = treatment ? { ...treatment } : null;
    this.treatmentDirty = false;
  }

  updateTreatmentDraft(patch: Partial<TextTreatment>): void {
    if (!this.treatmentDraft) return;
    this.treatmentDraft = { ...this.treatmentDraft, ...patch };
    this.treatmentDirty = true;
  }

  async refresh(): Promise<void> {
    const compositionId = studio.activeCompId;
    if (!compositionId) {
      this.state = null;
      return;
    }
    this.loading = true;
    this.error = null;
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.state', {
        projectId: app.activeProject.projectId,
        compositionId,
      });
      if (res.textAudioState) this.state = res.textAudioState;
      if (res.textAudioState && this.scriptDraftCompositionId !== res.textAudioState.compositionId) {
        this.scriptDraftCompositionId = res.textAudioState.compositionId;
        this.scriptDraft = res.textAudioState.textAudio.script;
      }
      if (
        this.selectedPassageId &&
        !this.passages.some((passage) => passage.passage_id === this.selectedPassageId)
      ) {
        this.selectedPassageId = null;
      }
      this.syncTreatmentDraft();
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Chargement de l’atelier Texte impossible.';
    } finally {
      this.initializedKey = `${app.activeProject.projectId}::${compositionId}`;
      this.loading = false;
    }
  }

  private applyResponse(res: TextAudioResponse): void {
    if (res.textAudioState) {
      this.state = res.textAudioState;
      this.scriptDraftCompositionId = res.textAudioState.compositionId;
      this.scriptDraft = res.textAudioState.textAudio.script;
    }
    if (res.selectedPassageId) this.selectedPassageId = res.selectedPassageId;
    this.syncTreatmentDraft();
  }

  async applyEdits(edits: TextAudioEdit[], label?: string): Promise<boolean> {
    const composition = this.composition;
    if (!composition) {
      app.notify('error', 'Ouvre un montage pour modifier le texte et l’audio.');
      return false;
    }
    if (edits.length === 0) return false;
    this.busy = true;
    this.error = null;
    studio.pushUndo();
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.apply', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        operations: edits,
      });
      if (res.composition) studio.replaceComposition(res.composition);
      this.applyResponse(res);
      if (label) app.notify('success', label);
      return true;
    } catch (err) {
      studio.dropUndo();
      const message = err instanceof Error ? err.message : 'Modification texte & audio refusée.';
      this.error = message;
      app.notify('error', message);
      return false;
    } finally {
      this.busy = false;
    }
  }

  setScriptDraft(text: string): void {
    this.scriptDraft = text;
    this.scriptSyncPending = true;
    if (app.activeProject.projectId) {
      workspaceLeases.touchHumanActivity(
        app.activeProject.projectId,
        'script',
        app.activeProject.projectId || '*',
      );
    }
    if (this.scriptApplyTimer !== null) window.clearTimeout(this.scriptApplyTimer);
    this.scriptApplyTimer = window.setTimeout(() => {
      this.scriptApplyTimer = null;
      void this.commitScript();
    }, 700);
  }

  async flushScriptDraft(): Promise<void> {
    if (this.scriptApplyTimer !== null) {
      window.clearTimeout(this.scriptApplyTimer);
      this.scriptApplyTimer = null;
    }
    const projectId = app.activeProject.projectId;
    const compositionId = this.state?.compositionId;
    const sync = this.textAudio?.script_timeline_sync ?? false;
    const savedScript = this.textAudio?.script ?? '';
    const draft = this.scriptDraft;
    this.scriptSyncPending = false;
    if (!projectId || !compositionId || draft === savedScript) return;
    try {
      await bridge.call('studio.text_audio.apply', {
        projectId,
        compositionId,
        operations: [{ action: sync ? 'reconcile_script_live' : 'set_script', text: draft }],
      });
    } catch {
      // ignore errors if project switched during flush
    }
  }

  async commitScript(): Promise<void> {
    try {
      const textAudio = this.textAudio;
      if (!textAudio) return;
      if (textAudio.script === this.scriptDraft) return;
      if (textAudio.script_timeline_sync) {
        await this.applyEdits([{ action: 'reconcile_script_live', text: this.scriptDraft }]);
        return;
      }
      await this.applyEdits([{ action: 'set_script', text: this.scriptDraft }]);
    } finally {
      this.scriptSyncPending = false;
    }
  }

  async generateClipsFromScript(): Promise<void> {
    await this.applyEdits(
      [{ action: 'generate_clips_from_manual_script', replace_existing: false }],
      'Clips générés depuis le script.',
    );
  }

  async toggleScriptSync(): Promise<void> {
    const textAudio = this.textAudio;
    if (!textAudio) return;
    await this.applyEdits(
      [{ action: 'set_script_timeline_sync', enabled: !textAudio.script_timeline_sync }],
      textAudio.script_timeline_sync ? 'Synchro script désactivée.' : 'Synchro script activée.',
    );
  }

  async cyclePassageReview(passage: ScriptPassage): Promise<void> {
    await this.applyEdits([
      {
        action: 'set_review_state',
        passage_id: passage.passage_id,
        state: nextReviewState(passage.review_state),
      },
    ]);
  }

  async markPassage(passageId: string, state: PassageReviewState): Promise<void> {
    await this.applyEdits([{ action: 'set_review_state', passage_id: passageId, state }]);
  }

  async updatePassageText(passage: ScriptPassage, text: string): Promise<void> {
    if (text === passage.text) return;
    await this.applyEdits([
      { action: 'upsert_passage', passage: { ...passage, text } },
    ]);
  }

  async updatePassageBounds(passage: ScriptPassage, startUs: number, endUs: number): Promise<void> {
    if (endUs <= startUs) {
      app.notify('error', 'La fin du passage doit suivre son début.');
      return;
    }
    await this.applyEdits([
      { action: 'upsert_passage', passage: { ...passage, start_us: startUs, end_us: endUs } },
    ]);
  }

  async updatePassageNotes(
    passage: ScriptPassage,
    patch: { intent?: string; placement_notes?: string },
  ): Promise<void> {
    await this.applyEdits([{ action: 'upsert_passage', passage: { ...passage, ...patch } }]);
  }

  async splitSelectedPassage(): Promise<void> {
    const composition = this.composition;
    const passageId = this.selectedPassageId;
    if (!composition || !passageId) return;
    this.busy = true;
    studio.pushUndo();
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.split_passage', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        passageId,
        playheadUs: Math.round(studio.playheadUs),
      });
      if (res.composition) studio.replaceComposition(res.composition);
      this.applyResponse(res);
      app.notify('success', 'Passage scindé au curseur.');
    } catch (err) {
      studio.dropUndo();
      app.notify('error', err instanceof Error ? err.message : 'Scission impossible.');
    } finally {
      this.busy = false;
    }
  }

  async deleteSelectedPassage(): Promise<void> {
    const composition = this.composition;
    const passageId = this.selectedPassageId;
    if (!composition || !passageId) return;
    this.busy = true;
    studio.pushUndo();
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.delete_passage', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        passageId,
      });
      if (res.composition) studio.replaceComposition(res.composition);
      this.selectedPassageId = null;
      this.applyResponse(res);
      app.notify('info', 'Passage supprimé.');
    } catch (err) {
      studio.dropUndo();
      app.notify('error', err instanceof Error ? err.message : 'Suppression impossible.');
    } finally {
      this.busy = false;
    }
  }

  async saveTreatment(): Promise<void> {
    const draft = this.treatmentDraft;
    if (!draft) return;
    const ok = await this.applyEdits(
      [{ action: 'set_treatment', treatment: draft }],
      'Traitement texte enregistré.',
    );
    if (ok) this.treatmentDirty = false;
  }

  async applyRecipe(): Promise<void> {
    const composition = this.composition;
    const clipId = this.selectedClipId;
    if (!composition || !clipId) {
      app.notify('info', 'Sélectionne un clip texte pour appliquer une recette.');
      return;
    }
    this.busy = true;
    studio.pushUndo();
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.apply_recipe', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        clipId,
        durationFrames: Math.round(this.recipeDurationFrames),
        targets: [{ target: this.selectedTarget }],
        recipe: this.selectedRecipe,
      });
      if (res.composition) studio.replaceComposition(res.composition);
      this.applyResponse(res);
      app.notify('success', 'Recette d’animation appliquée.');
    } catch (err) {
      studio.dropUndo();
      app.notify('error', err instanceof Error ? err.message : 'Recette refusée.');
    } finally {
      this.busy = false;
    }
  }

  async removeAnimation(animationId: string): Promise<void> {
    await this.applyEdits([{ action: 'remove_animation', animation_id: animationId }]);
  }

  async setAnimation(animation: import('./textAudioTypes').TextAnimation): Promise<void> {
    await this.applyEdits([{ action: 'set_animation', animation }]);
  }

  async toggleDecoration(kind: 'underline' | 'arrow'): Promise<void> {
    const clipId = this.selectedClipId;
    if (!clipId) {
      app.notify('info', 'Sélectionne un clip texte pour décorer un mot.');
      return;
    }
    const existing = this.decorations.find((decoration) => decoration.kind === kind);
    if (existing) {
      await this.applyEdits([{ action: 'remove_decoration', decoration_id: existing.decoration_id }]);
      return;
    }
    const tokenId = this.selectedTokenId;
    await this.applyEdits([
      {
        action: 'set_decoration',
        decoration: {
          decoration_id: `deco-${Date.now().toString(36)}`,
          clip_id: clipId,
          kind,
          token_ids: tokenId ? [tokenId] : [],
          color_hex: '#F5C542',
          thickness_px: kind === 'underline' ? 4 : 3,
          offset_px: 8,
        },
      },
    ]);
  }

  async setRenderEngine(engine: string): Promise<void> {
    const composition = this.composition;
    if (!composition) return;
    this.busy = true;
    try {
      const res = await bridge.call<TextAudioResponse>('studio.text_audio.set_render_engine', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
        engine,
      });
      if (res.composition) studio.replaceComposition(res.composition);
      this.applyResponse(res);
      app.notify('success', 'Moteur de rendu mis à jour.');
    } catch (err) {
      app.notify('error', err instanceof Error ? err.message : 'Moteur indisponible.');
    } finally {
      this.busy = false;
    }
  }

  async addReview(): Promise<void> {
    if (!this.canAddReview) return;
    const record = {
      review_id: `review-${Date.now().toString(36)}`,
      revision: this.state?.revision ?? 0,
      passage_id: this.selectedPassageId,
      author: 'Studio',
      observation: this.newReviewDraft.trim(),
      issues: [],
    };
    const ok = await this.applyEdits(
      [{ action: 'add_review', record }],
      'Observation de revue ajoutée.',
    );
    if (ok) this.newReviewDraft = '';
  }

  async refreshCapcut(): Promise<void> {
    const composition = this.composition;
    if (!composition) return;
    this.capcutLoading = true;
    try {
      this.capcut = await bridge.call<CapcutCaptionStatus>('studio.capcut.status', {
        projectId: app.activeProject.projectId,
        compositionId: composition.composition_id,
      });
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Statut CapCut indisponible.';
    } finally {
      this.capcutLoading = false;
    }
  }
}

export const textAudio = new TextAudioStore();
