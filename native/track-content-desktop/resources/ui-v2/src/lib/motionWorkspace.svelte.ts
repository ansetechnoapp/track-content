import { studio } from './studio.svelte';
import { app } from './state.svelte';
import { bridge } from './ipc';
import { motionCraftLive } from './studio/motionCraftLive.svelte';
import type { LiveCamera25dPreview } from '../components/studio/motion-workspace/motionSuperpowersHelpers';
import {
  normalizeAnimationProperty,
  normalizeKeyframeInterpolation,
} from './studio/studioHelpers';
import {
  keyframeSelectionKey,
  parseKeyframeSelectionKey,
} from '../components/studio/motion-workspace/motionKeyframeHelpers';
import { createDefaultShapeRig } from '../components/studio/preview/previewVectorRig';
import type { Composition, CompositionClipMask, TextClipBoxStyle, VectorRigSpec } from './types';

export interface MotionIsolationContext {
  kind: 'template' | 'group';
  id: string;
  label: string;
  memberClipIds: string[];
  trackIds: string[];
}

export type MotionToolId =
  | 'select'
  | 'node'
  | 'anchor'
  | 'shape'
  | 'pen'
  | 'text'
  | 'mask'
  | 'hand';

export type MotionShapePreset =
  | 'rect'
  | 'rounded_rect'
  | 'circle'
  | 'line'
  | 'arrow'
  | 'viewfinder'
  | 'path_wave';

export type MotionTimelineMode = 'actions' | 'tracks' | 'dopesheet' | 'graph';
export type MotionWorkspaceMode = 'stage' | 'pro' | 'live_scene';
export type MotionInspectorTab = 'design' | 'layers' | 'superpowers';
export type MotionLeftDrawerTab =
  | 'Médias'
  | 'Texte'
  | 'Effects'
  | 'Template'
  | 'Skills'
  | 'Séquences'
  | null;

export type EasingPresetId =
  | 'linear'
  | 'ease'
  | 'ease_out_expo'
  | 'snap'
  | 'overshoot'
  | 'hold';

const EASING_BEZIER_MAP: Record<
  Exclude<EasingPresetId, 'linear' | 'hold'>,
  [number, number, number, number]
> = {
  ease: [0.42, 0.0, 0.58, 1.0],
  ease_out_expo: [0.16, 1.0, 0.3, 1.0],
  snap: [0.2, 0.9, 0.25, 1.0],
  overshoot: [0.34, 1.56, 0.64, 1.0],
};

class MotionWorkspaceStore {
  activeTool = $state<MotionToolId>('select');
  shapePreset = $state<MotionShapePreset>('rounded_rect');
  shapeFillColor = $state<string>('#22b8cf');
  shapeStrokeColor = $state<string>('#ffffff');
  shapeStrokeWidth = $state<number>(2);
  workspaceMode = $state<MotionWorkspaceMode>('stage');
  activeLiveSceneClipId = $state<string | null>(null);
  cameraRecordArmed = $state<boolean>(false);
  selectedStageLightId = $state<string | null>(null);
  rigEditClipId = $state<string | null>(null);
  worldCatalog = $state<import('./types').StageWorldPresetInfo[]>([]);
  selectedStageActionId = $state<string | null>(null);
  timelineMode = $state<MotionTimelineMode>('actions');
  wireframeMode = $state<boolean>(false);
  soloTrackIds = $state<string[]>([]);
  leftDrawerTab = $state<MotionLeftDrawerTab>(null);
  rightInspectorOpen = $state<boolean>(true);
  rightInspectorTab = $state<MotionInspectorTab>('design');
  selectedAnimProp = $state<string>('PositionX');
  filterAnimatedOnly = $state<boolean>(false);
  selectedKeyframeKeys = $state<string[]>([]);
  copiedKeyframes = $state<
    Array<{
      property: string;
      relativeFrame: number;
      value: number;
      interpolation: 'Hold' | 'Linear' | 'CubicBezier';
      x1: number;
      y1: number;
      x2: number;
      y2: number;
    }>
  >([]);
  shyTrackIds = $state<string[]>([]);
  hideShyTracks = $state<boolean>(false);
  selectedGroupId = $state<string | null>(null);
  graphMode = $state<'curve' | 'speed'>('curve');
  selectedVectorElementIndex = $state<number>(0);
  liveVectorRigOverride = $state<{ clipId: string; rig: VectorRigSpec } | null>(null);
  liveMaskOverride = $state<{ clipId: string; mask: CompositionClipMask } | null>(null);
  showMotionPath = $state<boolean>(true);
  isolationContext = $state<MotionIsolationContext | null>(null);
  liveCamera25d = $state<LiveCamera25dPreview | null>(null);
  trackDepthZ = $state<Record<string, number>>({});

  private lastContextKey = '';

  syncCompositionContext(projectId: string | null, compositionId: string | null): void {
    const key = `${projectId ?? ''}::${compositionId ?? ''}`;
    if (this.lastContextKey === '') {
      this.lastContextKey = key;
      return;
    }
    if (key !== this.lastContextKey) {
      this.lastContextKey = key;
      this.soloTrackIds = [];
      this.selectedKeyframeKeys = [];
      this.shyTrackIds = [];
      this.hideShyTracks = false;
      this.selectedGroupId = null;
      this.selectedVectorElementIndex = 0;
      this.rigEditClipId = null;
      this.liveVectorRigOverride = null;
      this.liveMaskOverride = null;
      this.isolationContext = null;
      this.liveCamera25d = null;
      this.trackDepthZ = {};
      this.activeLiveSceneClipId = null;
    }
  }

  async bakeAudioReactive(opts: {
    targetClipId: string;
    audioClipId: string;
    property: string;
    baseValue?: number;
    amplitude?: number;
    threshold?: number;
    smoothing?: number;
    stepFrames?: number;
    replaceExisting?: boolean;
  }): Promise<Record<string, unknown> | null> {
    return studio.mutate('studio.composition.bake_audio_reactive', opts);
  }

  async applyCamera25d(opts: {
    startUs: number;
    durationUs: number;
    panX: number;
    panY: number;
    zoom: number;
    tiltDeg?: number;
    easing?: string;
    trackDepths: Record<string, number>;
    clipIds?: string[];
  }): Promise<Record<string, unknown> | null> {
    const res = await studio.mutate('studio.composition.apply_camera_25d', opts);
    this.liveCamera25d = null;
    return res;
  }

  async exportMotionSceneJson(): Promise<unknown> {
    const res = await bridge.call<{ scene?: unknown }>('studio.composition.export_motion_scene_json', {
      projectId: studio.data?.projectId,
      compositionId: studio.activeComp?.composition_id,
    });
    return res?.scene ?? null;
  }

  async applyMotionSceneJson(patch: Record<string, unknown> | string): Promise<Record<string, unknown> | null> {
    return studio.mutate('studio.composition.apply_motion_scene_json', { patch });
  }

  toggleShyTrack(trackId: string): void {
    if (this.shyTrackIds.includes(trackId)) {
      this.shyTrackIds = this.shyTrackIds.filter((id) => id !== trackId);
    } else {
      this.shyTrackIds = [...this.shyTrackIds, trackId];
    }
  }

  isTrackShy(trackId: string): boolean {
    return this.shyTrackIds.includes(trackId);
  }

  selectKeyframe(key: string, additive: boolean): void {
    if (!additive) {
      this.selectedKeyframeKeys = [key];
    } else if (this.selectedKeyframeKeys.includes(key)) {
      this.selectedKeyframeKeys = this.selectedKeyframeKeys.filter((k) => k !== key);
    } else {
      this.selectedKeyframeKeys = [...this.selectedKeyframeKeys, key];
    }
  }

  setSelectedKeyframes(keys: string[]): void {
    this.selectedKeyframeKeys = [...new Set(keys)];
  }

  clearKeyframeSelection(): void {
    this.selectedKeyframeKeys = [];
  }

  async upsertTransformGroup(opts: {
    groupId?: string;
    name: string;
    memberClipIds: string[];
  }): Promise<string | null> {
    const res = await studio.mutate('studio.composition.upsert_transform_group', opts);
    return typeof res?.groupId === 'string' ? res.groupId : null;
  }

  async deleteTransformGroup(groupId: string): Promise<void> {
    await studio.mutate('studio.composition.delete_transform_group', { groupId });
    if (this.selectedGroupId === groupId) {
      this.selectedGroupId = null;
    }
    if (this.isolationContext?.kind === 'group' && this.isolationContext.id === groupId) {
      this.isolationContext = null;
    }
  }

  async setClipParentGroup(clipId: string, targetGroupId: string | null): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    if (targetGroupId) {
      const grp = (comp.transform_groups ?? []).find((g) => g.group_id === targetGroupId);
      if (!grp) return;
      const members = grp.member_clip_ids.includes(clipId)
        ? grp.member_clip_ids
        : [...grp.member_clip_ids, clipId];
      await this.upsertTransformGroup({
        groupId: grp.group_id,
        name: grp.name,
        memberClipIds: members,
      });
    } else {
      const current = (comp.transform_groups ?? []).find((g) =>
        g.member_clip_ids.includes(clipId),
      );
      if (!current) return;
      const remaining = current.member_clip_ids.filter((id) => id !== clipId);
      if (remaining.length === 0) {
        await this.deleteTransformGroup(current.group_id);
      } else {
        await this.upsertTransformGroup({
          groupId: current.group_id,
          name: current.name,
          memberClipIds: remaining,
        });
      }
    }
  }

  async batchUpdateKeyframes(
    clipId: string,
    remove: Array<{ property: string; frame: number }>,
    upsert: Array<{
      property: string;
      frame: number;
      value: number;
      interpolation: 'Hold' | 'Linear' | 'CubicBezier';
      x1?: number;
      y1?: number;
      x2?: number;
      y2?: number;
    }>,
  ): Promise<void> {
    await studio.mutate('studio.composition.batch_update_keyframes', {
      clipId,
      remove,
      upsert,
    });
  }

  copySelectedKeyframes(targetId: string): void {
    const comp = studio.activeComp;
    if (!comp) return;
    const selectedSet = new Set(this.selectedKeyframeKeys);
    const matching = (comp.keyframes ?? []).filter((k) =>
      selectedSet.has(keyframeSelectionKey(k.clip_id, k.property, k.frame)),
    );
    const scoped = matching.filter((k) => k.clip_id === targetId);
    if (scoped.length === 0) return;
    const minFrame = Math.min(...scoped.map((k) => k.frame));
    this.copiedKeyframes = scoped.map((k) => {
      const norm = normalizeKeyframeInterpolation(k.interpolation);
      return {
        property: k.property,
        relativeFrame: k.frame - minFrame,
        value: k.value,
        interpolation: norm.kind,
        x1: norm.x1,
        y1: norm.y1,
        x2: norm.x2,
        y2: norm.y2,
      };
    });
  }

  async pasteKeyframesAtFrame(targetId: string, anchorFrame: number): Promise<void> {
    if (this.copiedKeyframes.length === 0) return;
    const upsert = this.copiedKeyframes.map((k) => ({
      property: k.property,
      frame: Math.max(0, Math.round(anchorFrame + k.relativeFrame)),
      value: k.value,
      interpolation: k.interpolation,
      x1: k.x1,
      y1: k.y1,
      x2: k.x2,
      y2: k.y2,
    }));
    await this.batchUpdateKeyframes(targetId, [], upsert);
  }

  async deleteSelectedKeyframes(targetId: string): Promise<void> {
    const remove: Array<{ property: string; frame: number }> = [];
    for (const key of this.selectedKeyframeKeys) {
      const parsed = parseKeyframeSelectionKey(key);
      if (parsed && parsed.clipId === targetId) {
        remove.push({ property: parsed.property, frame: parsed.frame });
      }
    }
    if (remove.length === 0) return;
    await this.batchUpdateKeyframes(targetId, remove, []);
    this.selectedKeyframeKeys = [];
  }

  async applyEasyEaseToSelection(targetId: string): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const selectedSet = new Set(this.selectedKeyframeKeys);
    const scoped = (comp.keyframes ?? []).filter(
      (k) =>
        k.clip_id === targetId &&
        selectedSet.has(keyframeSelectionKey(k.clip_id, k.property, k.frame)),
    );
    if (scoped.length > 0) {
      const upsert = scoped.map((k) => ({
        property: k.property,
        frame: k.frame,
        value: k.value,
        interpolation: 'CubicBezier' as const,
        x1: 0.42,
        y1: 0.0,
        x2: 0.58,
        y2: 1.0,
      }));
      await this.batchUpdateKeyframes(targetId, [], upsert);
    } else {
      await this.applyEasingPresetAtPlayhead(targetId, this.selectedAnimProp, 'ease');
    }
  }

  get soloTrackSet(): Set<string> {
    return new Set(this.soloTrackIds);
  }

  toggleSoloTrack(trackId: string): void {
    if (this.soloTrackIds.includes(trackId)) {
      this.soloTrackIds = this.soloTrackIds.filter((id) => id !== trackId);
    } else {
      this.soloTrackIds = [...this.soloTrackIds, trackId];
    }
  }

  clearSoloTracks(): void {
    this.soloTrackIds = [];
  }

  toggleLeftDrawer(tab: Exclude<MotionLeftDrawerTab, null>): void {
    this.leftDrawerTab = this.leftDrawerTab === tab ? null : tab;
  }

  async toggleTemplateCollapse(instanceId: string, collapsed?: boolean): Promise<void> {
    await studio.mutate('studio.composition.toggle_template_collapse', {
      instanceId,
      ...(collapsed !== undefined ? { collapsed } : {}),
    });
  }

  async createDrawnShape(opts: {
    xPercent: number;
    yPercent: number;
    label: string;
    boxStyle: TextClipBoxStyle;
    keepTool?: boolean;
  }): Promise<void> {
    const res = await studio.mutate('studio.composition.add_graphic', {
      startUs: studio.playheadUs,
      durationUs: 4_000_000,
      label: opts.label,
      colorHex: this.shapeFillColor,
      xPercent: opts.xPercent,
      yPercent: opts.yPercent,
      boxStyle: opts.boxStyle,
    });
    const createdId = typeof res?.createdClipId === 'string' ? res.createdClipId : null;
    if (createdId) {
      studio.selectClip(createdId);
      this.selectedVectorElementIndex = 0;
    }
    if (!opts.keepTool) {
      this.activeTool = 'select';
    }
  }

  async createDrawnPath(opts: {
    xPercent: number;
    yPercent: number;
    widthPercent: number;
    heightPercent: number;
    vectorRig: VectorRigSpec;
  }): Promise<void> {
    const res = await studio.mutate('studio.composition.add_graphic', {
      startUs: studio.playheadUs,
      durationUs: 4_000_000,
      label: 'Tracé Plume',
      colorHex: this.shapeFillColor,
      xPercent: opts.xPercent,
      yPercent: opts.yPercent,
      boxStyle: {
        width_percent: opts.widthPercent,
        height_percent: opts.heightPercent,
        vector_rig: opts.vectorRig,
      },
    });
    const createdId = typeof res?.createdClipId === 'string' ? res.createdClipId : null;
    if (createdId) {
      studio.selectClip(createdId);
      this.selectedVectorElementIndex = 0;
    }
    this.activeTool = 'node';
  }

  async combineSelectedGraphics(operation: 'merge' | 'subtract'): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const gfxIds = new Set(comp.graphic_clips.map((g) => g.clip_id));
    const ids = studio.selectedClipIds.filter((id) => gfxIds.has(id));
    if (ids.length < 2) return;
    const res = await studio.mutate('studio.composition.combine_graphics', {
      clipIds: ids,
      operation,
    });
    const createdId = typeof res?.createdClipId === 'string' ? res.createdClipId : null;
    if (createdId) {
      studio.selectClip(createdId);
      this.selectedVectorElementIndex = 0;
    }
  }

  async importSvgGraphic(opts: {
    svgPath?: string;
    svgMarkup?: string;
    label?: string;
    startUs?: number;
    durationUs?: number;
  }): Promise<void> {
    const res = await studio.mutate('studio.composition.import_svg_graphic', opts);
    const createdId = typeof res?.createdClipId === 'string' ? res.createdClipId : null;
    if (createdId) {
      studio.selectClip(createdId);
      this.selectedVectorElementIndex = 0;
    }
  }

  async createShapeAt(
    xPercent: number,
    yPercent: number,
    preset: MotionShapePreset = this.shapePreset,
    keepTool = false
  ): Promise<void> {
    const built = createDefaultShapeRig(preset, this.shapeFillColor);
    const res = await studio.mutate('studio.composition.add_graphic', {
      startUs: studio.playheadUs,
      durationUs: 4_000_000,
      label: built.label,
      colorHex: this.shapeFillColor,
      xPercent,
      yPercent,
      boxStyle: built.boxStyle,
    });
    const createdId = typeof res?.createdClipId === 'string' ? res.createdClipId : null;
    if (createdId) {
      studio.selectClip(createdId);
    }
    if (!keepTool) {
      this.activeTool = 'select';
    }
  }

  async createTextAt(xPercent: number, yPercent: number, keepTool = false): Promise<void> {
    const res = await studio.mutate('studio.composition.add_text', {
      startUs: studio.playheadUs,
      xPercent,
      yPercent,
      text: 'Titre',
    });
    const createdId = typeof res?.createdClipId === 'string' ? res.createdClipId : null;
    if (createdId) {
      studio.selectClip(createdId);
    }
    if (!keepTool) {
      this.activeTool = 'select';
    }
  }

  async updateGraphic(clipId: string, patch: Record<string, unknown>): Promise<void> {
    await studio.mutate('studio.composition.update_graphic', {
      clipId,
      ...patch,
    });
  }

  async setClipMask(clipId: string, mask: CompositionClipMask | null): Promise<void> {
    await studio.mutate('studio.composition.set_clip_mask', {
      clipId,
      mask,
    });
  }

  async alignSelectedClips(
    alignment: 'left' | 'center_h' | 'right' | 'top' | 'center_v' | 'bottom'
  ): Promise<void> {
    const ids =
      studio.selectedClipIds.length > 0
        ? studio.selectedClipIds
        : studio.selectedClipId
          ? [studio.selectedClipId]
          : [];
    if (ids.length === 0) return;
    await studio.mutate('studio.composition.align_clips', {
      clipIds: ids,
      alignment,
      playheadUs: studio.playheadUs,
    });
  }

  async resetSelectedTransformations(): Promise<void> {
    if (!studio.selectedClipId) return;
    await studio.updateClipExtended(studio.selectedClipId, { resetTransformations: true });
  }

  private resolveTargetStartUs(comp: NonNullable<typeof studio.activeComp>, targetId: string): number {
    const grp = (comp.transform_groups ?? []).find((g) => g.group_id === targetId);
    if (grp) {
      let minStart = Infinity;
      for (const mid of grp.member_clip_ids) {
        const found =
          comp.video_clips.find((c) => c.clip_id === mid) ??
          comp.image_clips.find((c) => c.clip_id === mid) ??
          comp.text_clips.find((c) => c.clip_id === mid) ??
          comp.graphic_clips.find((c) => c.clip_id === mid) ??
          comp.quiz_clips.find((c) => c.clip_id === mid);
        if (found) minStart = Math.min(minStart, found.start_us);
      }
      if (minStart < Infinity) return minStart;
    }
    const clip =
      comp.video_clips.find((c) => c.clip_id === targetId) ??
      comp.image_clips.find((c) => c.clip_id === targetId) ??
      comp.text_clips.find((c) => c.clip_id === targetId) ??
      comp.graphic_clips.find((c) => c.clip_id === targetId) ??
      comp.quiz_clips.find((c) => c.clip_id === targetId);
    return clip?.start_us ?? 0;
  }

  async applyEasingPresetAtPlayhead(
    clipId: string,
    property: string,
    preset: EasingPresetId,
    explicitFrame?: number,
  ): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const normProp = normalizeAnimationProperty(property);
    const kfs = (comp.keyframes ?? []).filter(
      (k) => k.clip_id === clipId && normalizeAnimationProperty(k.property) === normProp
    );
    const fps = comp.fps_num / Math.max(1, comp.fps_den);
    const startUs = this.resolveTargetStartUs(comp, clipId);
    const localUs = Math.max(0, studio.playheadUs - startUs);
    const currentFrame = Math.round((localUs / 1_000_000) * fps);
    const sorted = [...kfs].sort((a, b) => a.frame - b.frame);
    const target =
      (explicitFrame !== undefined ? sorted.find((k) => k.frame === explicitFrame) : undefined) ??
      sorted.find((k) => k.frame === currentFrame) ??
      [...sorted].reverse().find((k) => k.frame <= currentFrame) ??
      sorted[0];

    const targetFrame = target?.frame ?? currentFrame;
    const targetValue = target?.value ?? studio.evaluateProperty(clipId, property, localUs);

    const interp = preset === 'linear' ? 'Linear' : preset === 'hold' ? 'Hold' : 'CubicBezier';
    const [x1, y1, x2, y2] =
      preset === 'linear' || preset === 'hold' ? [0.25, 0.1, 0.25, 1.0] : EASING_BEZIER_MAP[preset];

    await studio.updateClipExtended(clipId, {
      setKeyframe: {
        property,
        frame: targetFrame,
        value: targetValue,
        interpolation: interp,
        x1,
        y1,
        x2,
        y2,
      },
    });
  }

  get effectiveSoloTrackSet(): Set<string> {
    if (!this.isolationContext) return new Set(this.soloTrackIds);
    const iso = new Set(this.isolationContext.trackIds);
    if (this.soloTrackIds.length === 0) return iso;
    const inter = this.soloTrackIds.filter((id) => iso.has(id));
    return new Set(inter.length > 0 ? inter : this.isolationContext.trackIds);
  }

  private collectTrackIdsForClips(comp: Composition, clipIds: string[]): string[] {
    const wanted = new Set(clipIds);
    const tracks = new Set<string>();
    const scan = (list?: Array<{ clip_id: string; track_id: string }>) => {
      for (const c of list ?? []) {
        if (wanted.has(c.clip_id) && c.track_id) tracks.add(c.track_id);
      }
    };
    scan(comp.video_clips);
    scan(comp.image_clips);
    scan(comp.text_clips);
    scan(comp.graphic_clips);
    scan(comp.quiz_clips);
    scan(comp.audio_clips);
    return Array.from(tracks);
  }

  async enterTemplateIsolation(instanceId: string): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const inst = (comp.template_instances ?? []).find((t) => t.instance_id === instanceId);
    if (!inst) return;
    if (inst.is_collapsed) {
      await this.toggleTemplateCollapse(instanceId, false);
    }
    const freshComp = studio.activeComp ?? comp;
    const existingTrackIds = new Set((freshComp.tracks ?? []).map((t) => t.track_id));
    const trackSet = new Set<string>(this.collectTrackIdsForClips(freshComp, inst.member_clip_ids));
    for (const tid of Object.values(inst.track_ids ?? {})) {
      if (existingTrackIds.has(tid)) trackSet.add(tid);
    }
    this.isolationContext = {
      kind: 'template',
      id: inst.instance_id,
      label: inst.template_id,
      memberClipIds: [...inst.member_clip_ids],
      trackIds: Array.from(trackSet),
    };
    if (!studio.selectedClipId || !inst.member_clip_ids.includes(studio.selectedClipId)) {
      studio.selectClip(inst.master_clip_id);
    }
  }

  enterGroupIsolation(groupId: string): void {
    const comp = studio.activeComp;
    if (!comp) return;
    const grp = (comp.transform_groups ?? []).find((g) => g.group_id === groupId);
    if (!grp) return;
    const trackIds = this.collectTrackIdsForClips(comp, grp.member_clip_ids);
    this.isolationContext = {
      kind: 'group',
      id: grp.group_id,
      label: grp.name,
      memberClipIds: [...grp.member_clip_ids],
      trackIds,
    };
    this.selectedGroupId = grp.group_id;
  }

  exitIsolation(): void {
    this.isolationContext = null;
  }

  findIsolationTargetForClip(
    clipId: string,
  ): { kind: 'template' | 'group'; id: string; label: string } | null {
    const comp = studio.activeComp;
    if (!comp || !clipId) return null;
    const inst = (comp.template_instances ?? []).find(
      (t) => t.master_clip_id === clipId || t.member_clip_ids.includes(clipId),
    );
    if (inst) {
      return { kind: 'template', id: inst.instance_id, label: inst.template_id };
    }
    const grp = (comp.transform_groups ?? []).find((g) => g.member_clip_ids.includes(clipId));
    if (grp) {
      return { kind: 'group', id: grp.group_id, label: grp.name };
    }
    return null;
  }

  setWorkspaceMode(mode: MotionWorkspaceMode): void {
    this.workspaceMode = mode;
    if (mode === 'stage') {
      this.timelineMode = 'actions';
    } else if (mode === 'live_scene') {
      const pid = app.activeProject.projectId;
      const cid = studio.activeCompId;
      if (Object.keys(motionCraftLive.liveSceneIndex).length === 0 && pid && cid) {
        void motionCraftLive
          .syncCompositionLiveScenes(pid, cid, studio.activeComp?.revision)
          .then(() => this.resolveAndFocusLiveScene());
      } else {
        this.resolveAndFocusLiveScene();
      }
    } else if (this.timelineMode === 'actions') {
      this.timelineMode = 'tracks';
    }
  }

  private resolveAndFocusLiveScene(): void {
    const comp = studio.activeComp;
    if (!comp) return;
    const scenes = Object.values(motionCraftLive.liveSceneIndex).sort(
      (a, b) => a.startUs - b.startUs,
    );
    let targetId = this.activeLiveSceneClipId;
    if (targetId && !comp.video_clips.some((v) => v.clip_id === targetId)) {
      targetId = null;
    }
    if (!targetId && studio.selectedClipId && motionCraftLive.isKnownLiveSceneClip(studio.selectedClipId)) {
      targetId = studio.selectedClipId;
    }
    if (!targetId) {
      const under = scenes.find(
        (s) => studio.playheadUs >= s.startUs && studio.playheadUs < s.startUs + s.durationUs,
      );
      targetId = under?.clipId ?? scenes[0]?.clipId ?? null;
    }
    if (targetId) {
      this.focusLiveSceneClip(targetId);
    }
  }

  focusLiveSceneClip(clipId: string): void {
    const comp = studio.activeComp;
    if (!comp) return;
    const vclip = comp.video_clips.find((v) => v.clip_id === clipId);
    if (!vclip) return;
    this.activeLiveSceneClipId = clipId;
    motionCraftLive.dismissedClipId = null;
    studio.selectClip(clipId);
    const clipEnd = vclip.start_us + vclip.duration_us;
    if (studio.playheadUs < vclip.start_us || studio.playheadUs >= clipEnd) {
      studio.seek(vclip.start_us + Math.min(250_000, Math.round(vclip.duration_us * 0.2)));
    }
    const localSec = Math.max(0, (studio.playheadUs - vclip.start_us) / 1_000_000);
    void motionCraftLive.loadClip(clipId, localSec);
  }

  /** Passerelle 1-clic ou double-clic `Montage vidéo → ◈ Scène vivante` (façon DaVinci Edit ↔ Fusion). */
  openLiveScene(clipId: string): void {
    if (!clipId) return;
    const pid = studio.data?.projectId ?? app.activeProject.projectId ?? '';
    const cid = studio.activeComp?.composition_id ?? '';
    if (pid && cid) {
      this.lastContextKey = `${pid}::${cid}`;
    }
    this.workspaceMode = 'live_scene';
    this.rightInspectorOpen = true;
    this.focusLiveSceneClip(clipId);
    void app.openStudioView('timeline');
  }

  exitLiveSceneToMontage(): void {
    motionCraftLive.selectElement(null);
    void app.openStudioView('montage_video');
  }

  async setClipStageMeta(params: {
    clipId: string;
    role?: string;
    zDepth?: number;
    groundOffsetY?: number;
    behindCharacters?: boolean;
  }): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    await studio.mutate('studio.stage.set_clip_meta', {
      ...params,
    });
  }

  async upsertStageAction(params: {
    actionId?: string;
    targetClipId: string;
    kind: string;
    startUs: number;
    durationUs: number;
    easing?: string;
    intensity?: number;
  }): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const res = (await studio.mutate('studio.stage.upsert_action', {
      ...params,
    })) as { actionId?: string } | undefined;
    if (typeof res?.actionId === 'string') {
      this.selectedStageActionId = res.actionId;
    }
  }

  async deleteStageAction(actionId: string): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    await studio.mutate('studio.stage.delete_action', {
      actionId,
    });
    if (this.selectedStageActionId === actionId) {
      this.selectedStageActionId = null;
    }
  }

  async setStageCamera(params: {
    focusMode?: unknown;
    aperture?: number;
    unifiedEasing?: string;
    keyframes?: unknown[];
    upsertKey?: unknown;
    clearKeys?: boolean;
  }): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    await studio.mutate('studio.stage.set_camera', {
      ...params,
    });
  }

  async recordCameraPoseAtPlayhead(pose: {
    pan_x: number;
    pan_y: number;
    zoom: number;
    tilt_deg?: number;
  }): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const fps = (comp.fps_num || 30) / Math.max(1, comp.fps_den || 1);
    const frame = Math.max(0, Math.round((studio.playheadUs / 1_000_000) * fps));
    await this.setStageCamera({
      upsertKey: {
        frame,
        pan_x: pose.pan_x,
        pan_y: pose.pan_y,
        zoom: pose.zoom,
        tilt_deg: pose.tilt_deg ?? 0,
      },
    });
  }

  async applyStagePatch(patch: unknown): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    await studio.mutate('studio.stage.apply_patch', {
      patch,
    });
  }

  async loadStageWorldCatalog(): Promise<void> {
    if (this.worldCatalog.length > 0) return;
    try {
      const res = (await bridge.call('studio.stage.world_list', {})) as {
        worlds?: import('./types').StageWorldPresetInfo[];
      };
      if (Array.isArray(res?.worlds)) {
        this.worldCatalog = res.worlds;
      }
    } catch {
      // Silencieux si le pont n'est pas encore prêt
    }
  }

  async applyStageWorld(params: {
    worldId: string | null;
    includeDefaultLights?: boolean;
    clearLights?: boolean;
    overrides?: Record<string, unknown>;
  }): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    await studio.mutate('studio.stage.world_apply', {
      worldId: params.worldId,
      includeDefaultLights: params.includeDefaultLights,
      clearLights: params.clearLights ?? false,
      overrides: params.overrides,
    });
    if (params.worldId === null && params.clearLights) {
      this.selectedStageLightId = null;
    }
  }

  async upsertStageLight(params: {
    lightId?: string;
    name?: string;
    preset?: import('./types').StageLightPreset;
    colorHex?: string;
    intensity?: number;
    radiusPercent?: number;
    softness?: number;
    blendMode?: import('./types').StageLightBlendMode;
    enabled?: boolean;
    unifiedEasing?: import('./types').StageUnifiedEasing;
    keyframes?: import('./types').StageLightKey[];
    upsertKey?: import('./types').StageLightKey;
    clearKeys?: boolean;
  }): Promise<string | null> {
    const comp = studio.activeComp;
    if (!comp) return null;
    const res = (await studio.mutate('studio.stage.light_upsert', params)) as {
      lightId?: string;
    } | null;
    return res?.lightId ?? params.lightId ?? null;
  }

  async deleteStageLight(lightId: string): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    await studio.mutate('studio.stage.light_delete', { lightId });
    if (this.selectedStageLightId === lightId) {
      this.selectedStageLightId = null;
    }
  }

  async setStageRig(
    clipId: string,
    bodyRig: import('./types').CharacterBodyRig | null,
  ): Promise<Record<string, unknown> | null> {
    const comp = studio.activeComp;
    if (!comp) return null;
    return studio.mutate('studio.stage.rig_set', { clipId, bodyRig });
  }

  async autoFitStageRig(clipId: string): Promise<import('./types').CharacterBodyRig | null> {
    const comp = studio.activeComp;
    if (!comp) return null;
    const res = (await studio.mutate('studio.stage.rig_auto_fit', { clipId })) as {
      bodyRig?: import('./types').CharacterBodyRig;
    } | null;
    return res?.bodyRig ?? null;
  }

  async composeStageShot(
    shot: Record<string, unknown>,
    dryRun = false,
  ): Promise<Record<string, unknown> | null> {
    const comp = studio.activeComp;
    if (!comp) return null;
    if (dryRun) {
      const res = await bridge.call<Record<string, unknown>>('studio.stage.compose_shot', {
        projectId: studio.data?.projectId,
        compositionId: comp.composition_id,
        shot,
        dryRun: true,
      });
      return res ?? null;
    }
    return studio.mutate('studio.stage.compose_shot', { shot, dryRun: false });
  }

  /** Passerelle 1-clic `Montage vidéo → Plateau` : ouvre la sélection courante en Mode Plateau. */
  openSelectionInStage(clipIds?: string[]): void {
    const comp = studio.activeComp;
    if (!comp) return;
    const candidates = clipIds?.length
      ? clipIds
      : studio.selectedClipIds.length
        ? studio.selectedClipIds
        : studio.selectedClipId
          ? [studio.selectedClipId]
          : [];
    const spans: Array<{ id: string; start: number; end: number }> = [];
    const push = (id: string, startUs: number, durationUs: number) => {
      spans.push({ id, start: startUs, end: startUs + durationUs });
    };
    for (const id of candidates) {
      const video = comp.video_clips?.find((c) => c.clip_id === id);
      if (video) { push(id, video.start_us, video.duration_us); continue; }
      const image = comp.image_clips?.find((c) => c.clip_id === id);
      if (image) { push(id, image.start_us, image.duration_us); continue; }
      const text = comp.text_clips?.find((c) => c.clip_id === id);
      if (text) { push(id, text.start_us, text.duration_us); continue; }
      const graphic = comp.graphic_clips?.find((c) => c.clip_id === id);
      if (graphic) { push(id, graphic.start_us, graphic.duration_us); continue; }
      const quiz = comp.quiz_clips?.find((c) => c.clip_id === id);
      if (quiz) push(id, quiz.start_us, quiz.duration_us);
    }
    const targetIds = spans.map((span) => span.id);
    if (spans.length > 0) {
      const overlapStart = Math.max(...spans.map((span) => span.start));
      const overlapEnd = Math.min(...spans.map((span) => span.end));
      const contiguous = overlapStart <= overlapEnd;
      const intervalStart = contiguous ? overlapStart : spans[0].start;
      const intervalEnd = contiguous ? overlapEnd : spans[0].end;
      if (studio.playheadUs < intervalStart || studio.playheadUs > intervalEnd) {
        studio.seek(intervalStart);
      }
      studio.selectClip(targetIds[0] ?? null);
    }
    this.selectedStageLightId = null;
    this.setWorkspaceMode('stage');
    void app.openStudioView('timeline');
  }

  async recordLightPoseAtPlayhead(
    lightId: string,
    xPercent: number,
    yPercent: number,
  ): Promise<void> {
    const comp = studio.activeComp;
    if (!comp) return;
    const fps = (comp.fps_num || 30) / Math.max(1, comp.fps_den || 1);
    const frame = Math.max(0, Math.round((studio.playheadUs / 1_000_000) * fps));
    await this.upsertStageLight({
      lightId,
      upsertKey: { frame, x_percent: xPercent, y_percent: yPercent },
    });
  }
}

export const motionWorkspace = new MotionWorkspaceStore();
