/**
 * Moteur géométrique pur de la Toile de Planification.
 * Aucun accès DOM : uniquement des positions et des tracés SVG.
 */

import type { ActivePlanStepRecord, PlannerCreator } from '../../lib/activePlanner.svelte';

export type PlannerPhase =
  | 'ideation'
  | 'script'
  | 'audio'
  | 'visuals'
  | 'assembly'
  | 'benchmark_audit'
  | 'delivery';

export type PlannerEdgeState = 'done' | 'active' | 'waiting' | 'future';

export interface PhaseMeta {
  id: PlannerPhase;
  label: string;
  icon: string;
}

export const PHASE_ORDER: PlannerPhase[] = [
  'ideation',
  'script',
  'audio',
  'visuals',
  'assembly',
  'benchmark_audit',
  'delivery',
];

export const PHASE_META: Record<PlannerPhase, PhaseMeta> = {
  ideation: { id: 'ideation', label: 'Idéation', icon: 'sparkles' },
  script: { id: 'script', label: 'Script', icon: 'text' },
  audio: { id: 'audio', label: 'Audio', icon: 'mic' },
  visuals: { id: 'visuals', label: 'Visuels', icon: 'media' },
  assembly: { id: 'assembly', label: 'Montage', icon: 'layers' },
  benchmark_audit: { id: 'benchmark_audit', label: 'Audit', icon: 'eye' },
  delivery: { id: 'delivery', label: 'Livraison', icon: 'export' },
};

export function phaseMeta(phase: string): PhaseMeta {
  return PHASE_META[phase as PlannerPhase] ?? { id: 'delivery', label: phase, icon: 'layers' };
}

export interface PlannerBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PlannerCoreNode extends PlannerBox {
  id: 'niche_core';
}

export interface PlannerCreatorNode extends PlannerBox {
  id: string;
  creator: PlannerCreator;
}

export interface PlannerStepNode extends PlannerBox {
  step: ActivePlanStepRecord;
}

export interface PlannerPhaseGroup extends PlannerBox {
  phase: PlannerPhase;
  label: string;
  icon: string;
  stepIds: string[];
}

export interface PlannerEdge {
  id: string;
  path: string;
  state: PlannerEdgeState;
}

export interface PlannerSkillFlow {
  path: string;
  fromId: string;
  toId: string;
}

export interface PlannerCanvasLayout {
  width: number;
  height: number;
  coreNode: PlannerCoreNode;
  creatorNodes: PlannerCreatorNode[];
  phaseGroups: PlannerPhaseGroup[];
  stepNodes: PlannerStepNode[];
  edges: PlannerEdge[];
  skillFlowEdge: PlannerSkillFlow | null;
}

export const CARD_WIDTH = 248;
export const CARD_HEIGHT = 128;
export const CARD_HEIGHT_HUMAN = 176;
export const CARD_GAP = 18;
export const PHASE_WIDTH = 276;
export const PHASE_GAP = 64;
export const PHASE_HEADER = 46;
export const CORE_WIDTH = 310;
export const CORE_HEIGHT = 96;
export const CREATOR_WIDTH = 168;
export const CREATOR_HEIGHT = 46;
const PADDING_X = 88;
const TOP_PADDING = 96;
const CORE_TO_ISLANDS = 132;

function statusState(status: string): PlannerEdgeState {
  if (status === 'done' || status === 'skipped') return 'done';
  if (status === 'waiting_human') return 'waiting';
  if (status === 'active' || status === 'blocked') return 'active';
  return 'future';
}

function stepHeight(step: ActivePlanStepRecord): number {
  return step.status === 'waiting_human' ? CARD_HEIGHT_HUMAN : CARD_HEIGHT;
}

/** Courbe verticale douce entre deux points alignés ou décalés. */
export function verticalCurve(x1: number, y1: number, x2: number, y2: number): string {
  const delta = Math.max(24, Math.abs(y2 - y1) * 0.55);
  return `M ${x1} ${y1} C ${x1} ${y1 + delta}, ${x2} ${y2 - delta}, ${x2} ${y2}`;
}

/** Grande courbe en S fluide entre deux colonnes de phases. */
export function phaseCurve(x1: number, y1: number, x2: number, y2: number): string {
  const reach = Math.max(60, (x2 - x1) * 0.5);
  return `M ${x1} ${y1} C ${x1 + reach} ${y1 + 46}, ${x2 - reach} ${y2 - 46}, ${x2} ${y2}`;
}

export function computeCanvasLayout(
  creators: PlannerCreator[],
  steps: ActivePlanStepRecord[],
  activeStepId: string | null,
): PlannerCanvasLayout {
  const ordered = steps
    .slice()
    .sort((left, right) => left.orderIndex - right.orderIndex);

  const byPhase = new Map<PlannerPhase, ActivePlanStepRecord[]>();
  for (const step of ordered) {
    const phase = (PHASE_META[step.phase as PlannerPhase] ? step.phase : 'delivery') as PlannerPhase;
    const bucket = byPhase.get(phase) ?? [];
    bucket.push(step);
    byPhase.set(phase, bucket);
  }
  const presentPhases = PHASE_ORDER.filter((phase) => (byPhase.get(phase) ?? []).length > 0);

  const POLE_ORDER: Record<string, number> = {
    local_leaders: 0,
    us_vanguard: 1,
    rising_challengers: 2,
  };
  const visibleCreators = creators
    .slice()
    .sort((left, right) => {
      const leftRank = POLE_ORDER[left.referenceTier ?? ''] ?? 3;
      const rightRank = POLE_ORDER[right.referenceTier ?? ''] ?? 3;
      if (leftRank !== rightRank) return leftRank - rightRank;
      return left.title.localeCompare(right.title);
    })
    .slice(0, 18);

  const MAX_PER_ROW = 6;
  const STEP_X = CREATOR_WIDTH + 18;
  const ROW_STEP_Y = CREATOR_HEIGHT + 16;
  const rowCount = visibleCreators.length > 0 ? Math.ceil(visibleCreators.length / MAX_PER_ROW) : 0;
  const perRow = rowCount > 0 ? Math.ceil(visibleCreators.length / rowCount) : 0;
  const maxRowWidth = perRow > 0 ? (perRow - 1) * STEP_X + CREATOR_WIDTH : 0;

  const coreCenterX = Math.max(
    PADDING_X + Math.max(0, presentPhases.length * (PHASE_WIDTH + PHASE_GAP) - PHASE_GAP) / 2,
    PADDING_X + maxRowWidth / 2,
  );

  const creatorNodes: PlannerCreatorNode[] = [];
  for (let row = 0; row < rowCount; row++) {
    const rowItems = visibleCreators.slice(row * perRow, (row + 1) * perRow);
    const rowSpan = (rowItems.length - 1) * STEP_X;
    const rowStartX = coreCenterX - rowSpan / 2 - CREATOR_WIDTH / 2;
    rowItems.forEach((creator, col) => {
      const ratio = rowItems.length === 1 ? 0.5 : col / (rowItems.length - 1);
      const lift = rowItems.length === 1 ? 0 : Math.sin(ratio * Math.PI) * 14;
      const x = rowStartX + col * STEP_X;
      const y = TOP_PADDING + row * ROW_STEP_Y - lift;
      creatorNodes.push({ id: creator.creatorId, creator, x, y, w: CREATOR_WIDTH, h: CREATOR_HEIGHT });
    });
  }

  const lastRowBottom =
    creatorNodes.length > 0
      ? Math.max(...creatorNodes.map((node) => node.y + node.h))
      : TOP_PADDING;
  const coreY = lastRowBottom + 56;
  const coreNode: PlannerCoreNode = {
    id: 'niche_core',
    x: coreCenterX - CORE_WIDTH / 2,
    y: coreY,
    w: CORE_WIDTH,
    h: CORE_HEIGHT,
  };

  const islandsTop = coreY + CORE_HEIGHT + CORE_TO_ISLANDS;
  const phaseGroups: PlannerPhaseGroup[] = [];
  const stepNodes: PlannerStepNode[] = [];

  presentPhases.forEach((phase, phaseIndex) => {
    const bucket = byPhase.get(phase) ?? [];
    const x = PADDING_X + phaseIndex * (PHASE_WIDTH + PHASE_GAP);
    let cursorY = islandsTop + PHASE_HEADER;
    for (const step of bucket) {
      const height = stepHeight(step);
      stepNodes.push({
        step,
        x: x + (PHASE_WIDTH - CARD_WIDTH) / 2,
        y: cursorY,
        w: CARD_WIDTH,
        h: height,
      });
      cursorY += height + CARD_GAP;
    }
    phaseGroups.push({
      phase,
      label: PHASE_META[phase].label,
      icon: PHASE_META[phase].icon,
      x,
      y: islandsTop,
      w: PHASE_WIDTH,
      h: cursorY - islandsTop,
      stepIds: bucket.map((step) => step.stepId),
    });
  });

  const byStepId = new Map(stepNodes.map((node) => [node.step.stepId, node]));
  const edges: PlannerEdge[] = [];
  for (let index = 0; index < ordered.length - 1; index += 1) {
    const current = byStepId.get(ordered[index].stepId);
    const next = byStepId.get(ordered[index + 1].stepId);
    if (!current || !next) continue;
    const sameColumn = Math.abs(current.x - next.x) < 1;
    const path = sameColumn
      ? verticalCurve(
          current.x + current.w / 2,
          current.y + current.h,
          next.x + next.w / 2,
          next.y,
        )
      : phaseCurve(
          current.x + current.w / 2,
          current.y + current.h - 12,
          next.x + next.w / 2,
          next.y + 12,
        );
    edges.push({
      id: `${current.step.stepId}->${next.step.stepId}`,
      path,
      state: statusState(next.step.status),
    });
  }

  let skillFlowEdge: PlannerSkillFlow | null = null;
  const activeNode = activeStepId ? byStepId.get(activeStepId) : null;
  if (activeNode) {
    skillFlowEdge = {
      fromId: coreNode.id,
      toId: activeNode.step.stepId,
      path: `M ${coreNode.x + coreNode.w / 2} ${coreNode.y + coreNode.h} C ${coreNode.x + coreNode.w / 2} ${coreNode.y + coreNode.h + 96}, ${activeNode.x + activeNode.w / 2} ${activeNode.y - 96}, ${activeNode.x + activeNode.w / 2} ${activeNode.y}`,
    };
  }

  const creatorsRight =
    creatorNodes.length > 0
      ? Math.max(...creatorNodes.map((node) => node.x + node.w + PADDING_X))
      : 0;
  const contentWidth = Math.max(
    coreNode.x + coreNode.w + PADDING_X,
    coreCenterX + 420,
    creatorsRight,
  );
  const width =
    presentPhases.length > 0
      ? Math.max(
          contentWidth,
          PADDING_X * 2 + presentPhases.length * (PHASE_WIDTH + PHASE_GAP) - PHASE_GAP,
        )
      : Math.max(contentWidth, 960);
  const height = Math.max(
    ...phaseGroups.map((group) => group.y + group.h + 120),
    islandsTop + 520,
  );

  return {
    width,
    height,
    coreNode,
    creatorNodes,
    phaseGroups,
    stepNodes,
    edges,
    skillFlowEdge,
  };
}
