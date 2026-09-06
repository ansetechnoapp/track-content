"use client";

import Image from "next/image";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type WheelEvent as ReactWheelEvent,
} from "react";
import {
  makeDefaultProductionProject,
  type ContentProductionProject,
  type ProductionAsset,
} from "../domain/content-production";
import { useProductionWorkspace } from "../features/production/workspace-store";
import styles from "./content-atlas-v4.module.css";
import type { StudioRoute } from "../features/studio/studio-session";
import { StudioContextBarSurface } from "../components/studio-context-bar";

type ToolKey = "select" | "hand" | "link" | "text" | "card" | "media" | "comment";
type ResizeDirection = "top-left" | "bottom-right";
type LinkRelation = "Inspire" | "Produit" | "Référence";
type InspectorTab = "details" | "links" | "history";
type NodeType =
  | "frame"
  | "idea"
  | "thought"
  | "question"
  | "observation"
  | "hypothesis"
  | "decision"
  | "niche"
  | "subniche"
  | "audience"
  | "tag"
  | "source"
  | "image"
  | "video"
  | "prompt"
  | "scene"
  | "sound"
  | "publication"
  | "channel"
  | "similar"
  | "variants"
  | "rights"
  | "capcut"
  | "comment"
  | "task"
  | "result"
  | "metric";

type VariantPreview = {
  label: string;
  body: string;
  image?: string;
};

type CanvasNode = {
  id: string;
  type: NodeType;
  title: string;
  body: string;
  x: number;
  y: number;
  width: number;
  height: number;
  image?: string;
  previewImages?: string[];
  prompt?: string;
  meta?: string;
  status?: string;
  step?: string;
  variant?: string;
  relations?: string[];
  variants?: VariantPreview[];
};

type CanvasConnection = {
  id: string;
  sourceId: string;
  targetId: string;
  tone: "purple" | "orange" | "blue" | "green" | "red" | "ink" | "dotted";
  relation?: LinkRelation;
};

type HistoryEvent = {
  id: string;
  title: string;
  detail: string;
  time: string;
  tone: "purple" | "green" | "orange";
};

type LibraryItem = {
  type: Exclude<NodeType, "frame" | "idea" | "variants" | "rights" | "capcut" | "comment">;
  label: string;
  icon: string;
};

const fallbackProject = makeDefaultProductionProject();
const CANVAS_STORAGE_VERSION = "v2";
const WORLD_WIDTH = 1500;
const WORLD_HEIGHT = 1120;
const NODE_ICONS: Record<NodeType, string> = {
  frame: "",
  idea: "✦",
  thought: "✎",
  question: "?",
  observation: "◉",
  hypothesis: "⌁",
  decision: "✓",
  niche: "◉",
  subniche: "⊙",
  audience: "♙",
  tag: "#",
  source: "▣",
  image: "▧",
  video: "▶",
  prompt: "⌁",
  scene: "▤",
  sound: "◖",
  publication: "↗",
  channel: "⌘",
  similar: "≈",
  variants: "◇",
  rights: "◇",
  capcut: "✂",
  comment: "☏",
  task: "□",
  result: "◈",
  metric: "⌁",
};

const NODE_TONE: Record<NodeType, string> = {
  frame: styles.frameNode,
  idea: styles.toneIdea,
  thought: styles.toneThought,
  question: styles.toneQuestion,
  observation: styles.toneObservation,
  hypothesis: styles.toneHypothesis,
  decision: styles.toneDecision,
  niche: styles.toneNiche,
  subniche: styles.toneSubniche,
  audience: styles.toneAudience,
  tag: styles.toneTag,
  source: styles.toneSource,
  image: styles.toneImage,
  video: styles.toneVideo,
  prompt: styles.tonePrompt,
  scene: styles.toneScene,
  sound: styles.toneSound,
  publication: styles.tonePublication,
  channel: styles.toneChannel,
  similar: styles.toneSimilar,
  variants: styles.toneVariants,
  rights: styles.toneRights,
  capcut: styles.toneCapcut,
  comment: styles.toneComment,
  task: styles.toneTask,
  result: styles.toneResult,
  metric: styles.toneMetric,
};

const NODE_LABEL: Record<NodeType, string> = {
  frame: "Chaîne",
  idea: "Idée centrale",
  thought: "Pensée",
  question: "Question",
  observation: "Observation",
  hypothesis: "Hypothèse",
  decision: "Décision",
  niche: "Niche",
  subniche: "Sous-niche",
  audience: "Audience",
  tag: "Tag",
  source: "Source vidéo",
  image: "Image",
  video: "Vidéo",
  prompt: "Prompt",
  scene: "Scène",
  sound: "Son",
  publication: "Publication",
  channel: "Chaîne",
  similar: "Idée similaire",
  variants: "Variantes",
  rights: "Droits",
  capcut: "Montage CapCut",
  comment: "Commentaire",
  task: "Tâche",
  result: "Résultat",
  metric: "Mesure",
};

const TOOL_OPTIONS: Array<{ key: ToolKey; label: string; icon: string }> = [
  { key: "select", label: "Sélectionner / déplacer", icon: "↖" },
  { key: "hand", label: "Déplacer le canvas", icon: "✋" },
  { key: "link", label: "Créer un lien", icon: "⌁" },
  { key: "text", label: "Ajouter une note texte", icon: "T" },
  { key: "card", label: "Ajouter une carte", icon: "▤" },
  { key: "media", label: "Ajouter un média", icon: "▧" },
  { key: "comment", label: "Ajouter un commentaire", icon: "◌" },
];

const PAGE_OPTIONS = [
  { label: "Carte maître", icon: "⌂", focusId: "idea-main" },
  { label: "Recherche", icon: "⌕", focusId: "question-main" },
  { label: "Variantes", icon: "◇", focusId: "variants-main" },
  { label: "Production", icon: "▤", focusId: "capcut-main" },
] as const;

type CanvasPage = (typeof PAGE_OPTIONS)[number]["label"];

const LIBRARY_GROUPS: Array<{ title: string; items: LibraryItem[] }> = [
  {
    title: "RÉFLÉCHIR",
    items: [
      { type: "thought", label: "Pensée", icon: "✎" },
      { type: "question", label: "Question", icon: "?" },
      { type: "observation", label: "Observation", icon: "◉" },
      { type: "hypothesis", label: "Hypothèse", icon: "⌁" },
      { type: "decision", label: "Décision", icon: "✓" },
    ],
  },
  {
    title: "CLASSER",
    items: [
      { type: "niche", label: "Niche", icon: "◉" },
      { type: "subniche", label: "Sous-niche", icon: "⊙" },
      { type: "audience", label: "Audience", icon: "♙" },
      { type: "tag", label: "Tag", icon: "#" },
    ],
  },
  {
    title: "PRODUIRE",
    items: [
      { type: "source", label: "Source", icon: "▣" },
      { type: "image", label: "Image", icon: "▧" },
      { type: "video", label: "Vidéo", icon: "▶" },
      { type: "prompt", label: "Prompt", icon: "⌁" },
      { type: "scene", label: "Scène", icon: "▤" },
      { type: "sound", label: "Son", icon: "◖" },
      { type: "publication", label: "Publication", icon: "↗" },
    ],
  },
  {
    title: "EXPLORER",
    items: [
      { type: "channel", label: "Chaîne", icon: "⌘" },
      { type: "similar", label: "Idée similaire", icon: "≈" },
    ],
  },
  {
    title: "SUIVRE",
    items: [
      { type: "task", label: "Tâche", icon: "□" },
      { type: "result", label: "Résultat", icon: "◈" },
      { type: "metric", label: "Mesure", icon: "⌁" },
    ],
  },
];

const DEFAULT_HISTORY: HistoryEvent[] = [
  {
    id: "history-1",
    title: "Canvas ouvert",
    detail: "Carte maître · projet local",
    time: "À l’instant",
    tone: "purple",
  },
  {
    id: "history-2",
    title: "Prompts reliés",
    detail: "12 prompts documentés depuis le Studio",
    time: "Aujourd’hui · 09:41",
    tone: "green",
  },
  {
    id: "history-3",
    title: "Variante B choisie",
    detail: "Transformation visuelle · à tester",
    time: "Hier · 18:20",
    tone: "orange",
  },
];

function assetAt(project: ContentProductionProject, index: number): ProductionAsset | undefined {
  return project.assets[index] ?? fallbackProject.assets[index];
}

function makeCanvasNodes(project: ContentProductionProject): CanvasNode[] {
  const asset1 = assetAt(project, 0);
  const asset2 = assetAt(project, 1);
  const asset4 = assetAt(project, 3);
  const asset7 = assetAt(project, 6);
  const asset12 = assetAt(project, 11);
  const imagePaths = [0, 1, 2, 3, 4, 5, 6, 7, 8].
    map((index) => assetAt(project, index)?.src).
    filter((src): src is string => Boolean(src));
  const variantImages = [asset2?.src, asset7?.src, asset12?.src].filter(
    (src): src is string => Boolean(src),
  );

  return [
    {
      id: "frame-chain",
      type: "frame",
      title: "CHAÎNE DE PRODUCTION",
      body: "",
      x: 335,
      y: 700,
      width: 1035,
      height: 315,
    },
    {
      id: "question-main",
      type: "question",
      title: "QUESTION",
      body: "Comment rendre la transformation irrésistible ?",
      x: 55,
      y: 100,
      width: 225,
      height: 128,
      meta: "Intention éditoriale",
    },
    {
      id: "niche-main",
      type: "niche",
      title: "NICHE",
      body: project.niche || "Rénovation et restauration",
      x: 480,
      y: 62,
      width: 230,
      height: 126,
      meta: "Ligne éditoriale",
    },
    {
      id: "subniche-main",
      type: "subniche",
      title: "SOUS-NICHE",
      body: "Maisons oubliées",
      x: 760,
      y: 94,
      width: 212,
      height: 105,
      meta: "Angle précis",
    },
    {
      id: "source-main",
      type: "source",
      title: "SOURCE VIDÉO",
      body: "Interview artisan restaurateur",
      x: 45,
      y: 315,
      width: 282,
      height: 150,
      image: asset1?.src,
      meta: "MP4 · 01:24 · à documenter",
      status: "À étudier",
    },
    {
      id: "idea-main",
      type: "idea",
      title: "IDÉE CENTRALE",
      body: project.title || "La maison oubliée reprend vie",
      x: 420,
      y: 280,
      width: 300,
      height: 158,
      meta: project.promise || "Une transformation lisible, étape par étape.",
      status: "Active",
    },
    {
      id: "observation-main",
      type: "observation",
      title: "OBSERVATION",
      body: "Le reveal maintient la curiosité",
      x: 800,
      y: 315,
      width: 235,
      height: 128,
      meta: "Fait observé",
    },
    {
      id: "hypothesis-main",
      type: "hypothesis",
      title: "HYPOTHÈSE",
      body: "Les avant/après + story émotionnelle = rétention maximale",
      x: 445,
      y: 498,
      width: 272,
      height: 138,
      meta: "À tester",
    },
    {
      id: "variants-main",
      type: "variants",
      title: "VARIANTES",
      body: "",
      x: 52,
      y: 525,
      width: 322,
      height: 278,
      variants: [
        { label: "VARIANTE A", body: "Focus sur l’émotion de découverte", image: variantImages[0] },
        { label: "VARIANTE B", body: "Focus sur la transformation visuelle", image: variantImages[1] },
        { label: "VARIANTE C", body: "Focus sur l’artisan et le savoir-faire", image: variantImages[2] },
      ],
      meta: "3 angles à comparer",
    },
    {
      id: "prompt-main",
      type: "prompt",
      title: "PROMPT VIDÉO",
      body: "Scène 04 · pose de l’encadrement",
      x: 795,
      y: 510,
      width: 285,
      height: 188,
      prompt: asset4?.prompt || "Prompt vidéo à documenter.",
      meta: "Image → vidéo · 9:16 · 5 s",
      status: "Documenté",
      relations: ["IMAGE · PLAN 04", "SCÈNE 04", "VARIANTE B"],
    },
    {
      id: "audience-main",
      type: "audience",
      title: "AUDIENCE",
      body: project.audience || "Curieux de rénovation et de savoir-faire manuel",
      x: 1050,
      y: 110,
      width: 260,
      height: 126,
      meta: "Public prioritaire",
    },
    {
      id: "rights-main",
      type: "rights",
      title: "DROITS",
      body: "Création originale · provenance conservée",
      x: 1065,
      y: 300,
      width: 250,
      height: 112,
      meta: "Garde-fou",
    },
    {
      id: "decision-main",
      type: "decision",
      title: "DÉCISION",
      body: "Tester la variante B sur un premier clip",
      x: 1080,
      y: 510,
      width: 258,
      height: 130,
      meta: "Prochaine expérience",
    },
    {
      id: "image-main",
      type: "image",
      title: "IMAGES · 9 plans / 5 s",
      body: "Plan 04 · version V2",
      x: 385,
      y: 758,
      width: 252,
      height: 222,
      image: asset4?.src,
      previewImages: imagePaths,
      prompt: asset4?.prompt,
      meta: "JPG · 1920 × 1080 · à vérifier",
      status: "À vérifier",
      step: "Images générées",
      variant: "V2",
      relations: ["PROMPT VIDÉO · SCÈNE 04", "SCÈNE 04", "VARIANTE B"],
    },
    {
      id: "video-main",
      type: "video",
      title: "CLIP VIDÉO · 00:05",
      body: "Raccord caméra · résultat à vérifier",
      x: 680,
      y: 758,
      width: 275,
      height: 222,
      image: asset4?.src,
      previewImages: [asset4?.src, assetAt(project, 4)?.src].filter(
        (src): src is string => Boolean(src),
      ),
      meta: "Image → vidéo · navigateur",
      status: "À vérifier",
      relations: ["IMAGE · PLAN 04", "MONTAGE CAPCUT"],
    },
    {
      id: "capcut-main",
      type: "capcut",
      title: "MONTAGE CAPCUT",
      body: "Montage final · piste principale",
      x: 1000,
      y: 758,
      width: 275,
      height: 222,
      image: asset12?.src || asset4?.src,
      meta: "9:16 · texte · musique autorisée",
      status: "À préparer",
      relations: ["CLIP VIDÉO · 00:05", "PUBLICATION"],
    },
    {
      id: "comment-main",
      type: "comment",
      title: "@Julie",
      body: "On peut raccourcir l’intro de 1 seconde ?",
      x: 1090,
      y: 690,
      width: 235,
      height: 92,
      meta: "Aujourd’hui · 10:32",
    },
  ];
}

const DEFAULT_CONNECTIONS: CanvasConnection[] = [
  { id: "question-idea", sourceId: "question-main", targetId: "idea-main", tone: "orange", relation: "Inspire" },
  { id: "source-idea", sourceId: "source-main", targetId: "idea-main", tone: "blue", relation: "Référence" },
  { id: "niche-idea", sourceId: "niche-main", targetId: "idea-main", tone: "purple", relation: "Inspire" },
  { id: "niche-subniche", sourceId: "niche-main", targetId: "subniche-main", tone: "purple", relation: "Référence" },
  { id: "niche-audience", sourceId: "niche-main", targetId: "audience-main", tone: "purple", relation: "Référence" },
  { id: "idea-observation", sourceId: "idea-main", targetId: "observation-main", tone: "orange", relation: "Inspire" },
  { id: "idea-hypothesis", sourceId: "idea-main", targetId: "hypothesis-main", tone: "red", relation: "Inspire" },
  { id: "idea-variants", sourceId: "idea-main", targetId: "variants-main", tone: "purple", relation: "Inspire" },
  { id: "idea-prompt", sourceId: "idea-main", targetId: "prompt-main", tone: "dotted", relation: "Produit" },
  { id: "idea-rights", sourceId: "idea-main", targetId: "rights-main", tone: "ink", relation: "Référence" },
  { id: "idea-decision", sourceId: "idea-main", targetId: "decision-main", tone: "purple", relation: "Produit" },
  { id: "prompt-image", sourceId: "prompt-main", targetId: "image-main", tone: "blue", relation: "Produit" },
  { id: "image-video", sourceId: "image-main", targetId: "video-main", tone: "green", relation: "Produit" },
  { id: "video-capcut", sourceId: "video-main", targetId: "capcut-main", tone: "ink", relation: "Produit" },
];

function makeId(prefix: string): string {
  if (typeof crypto !== "undefined" && "randomUUID" in crypto) return `${prefix}-${crypto.randomUUID()}`;
  return `${prefix}-${Date.now()}-${Math.round(Math.random() * 10000)}`;
}

function truncate(value: string, length: number): string {
  const compact = value.replace(/\s+/g, " ").trim();
  return compact.length > length ? `${compact.slice(0, length - 1)}…` : compact;
}

function rectanglesOverlap(a: Pick<CanvasNode, "x" | "y" | "width" | "height">, b: Pick<CanvasNode, "x" | "y" | "width" | "height">, padding = 14): boolean {
  return a.x < b.x + b.width + padding && a.x + a.width + padding > b.x && a.y < b.y + b.height + padding && a.y + a.height + padding > b.y;
}

function clampNodePosition(x: number, y: number, width: number, height: number): { x: number; y: number } {
  return {
    x: Math.max(18, Math.min(WORLD_WIDTH - width - 18, x)),
    y: Math.max(18, Math.min(WORLD_HEIGHT - height - 18, y)),
  };
}

function findOpenPosition(nodes: CanvasNode[], x: number, y: number, width = 220, height = 122): { x: number; y: number } {
  const candidates: Array<{ x: number; y: number }> = [];
  const offsets = [
    [0, 0], [260, 0], [-260, 0], [0, 175], [0, -175],
    [260, 175], [-260, 175], [260, -175], [-260, -175],
    [520, 0], [-520, 0], [520, 175], [-520, 175], [520, -175], [-520, -175],
  ];
  offsets.forEach(([offsetX, offsetY]) => candidates.push(clampNodePosition(x + offsetX, y + offsetY, width, height)));
  for (let radius = 2; radius <= 6; radius += 1) {
    for (let column = -radius; column <= radius; column += 1) {
      candidates.push(clampNodePosition(x + column * 250, y - radius * 165, width, height));
      candidates.push(clampNodePosition(x + column * 250, y + radius * 165, width, height));
    }
  }
  const movable = { x: 0, y: 0, width, height };
  for (const candidate of candidates) {
    movable.x = candidate.x;
    movable.y = candidate.y;
    if (!nodes.some((node) => node.type !== "frame" && rectanglesOverlap(movable, node))) return candidate;
  }
  return clampNodePosition(x, y, width, height);
}

function safeReadCanvas(key: string): { nodes: CanvasNode[]; connections: CanvasConnection[] } | null {
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { version?: string; nodes?: CanvasNode[]; connections?: CanvasConnection[] };
    if (parsed.version !== CANVAS_STORAGE_VERSION || !Array.isArray(parsed.nodes) || !Array.isArray(parsed.connections)) return null;
    const nodes = parsed.nodes.filter((node) => node && typeof node.id === "string" && node.type in NODE_LABEL && Number.isFinite(node.x) && Number.isFinite(node.y));
    const repairableTypes = new Set<NodeType>(["channel", "similar", "task", "result", "metric"]);
    const repairedNodes: CanvasNode[] = [];
    for (const node of nodes) {
      if (!repairableTypes.has(node.type)) {
        repairedNodes.push(node);
        continue;
      }
      const position = findOpenPosition(repairedNodes, node.x, node.y, node.width, node.height);
      repairedNodes.push({ ...node, ...position });
    }
    const nodeIds = new Set(repairedNodes.map((node) => node.id));
    const tones = new Set<CanvasConnection["tone"]>(["purple", "orange", "blue", "green", "red", "ink", "dotted"]);
    const connections = parsed.connections
      .filter((connection) => connection && nodeIds.has(connection.sourceId) && nodeIds.has(connection.targetId))
      .map((connection) => ({
        ...connection,
        tone: tones.has(connection.tone) ? connection.tone : "purple" as const,
        relation: connection.relation || DEFAULT_CONNECTIONS.find((defaultConnection) => defaultConnection.id === connection.id)?.relation || "Référence",
      }));
    return repairedNodes.length ? { nodes: repairedNodes, connections } : null;
  } catch {
    return null;
  }
}

function edgePoint(node: CanvasNode, side: "left" | "right"): { x: number; y: number } {
  return {
    x: node.x + (side === "right" ? node.width : 0),
    y: node.y + node.height / 2,
  };
}

function connectionPath(source: CanvasNode, target: CanvasNode): string {
  const sourceOnRight = target.x >= source.x;
  const from = edgePoint(source, sourceOnRight ? "right" : "left");
  const to = edgePoint(target, sourceOnRight ? "left" : "right");
  const direction = sourceOnRight ? 1 : -1;
  const bend = Math.max(50, Math.min(160, Math.abs(to.x - from.x) * 0.42));
  return `M ${from.x} ${from.y} C ${from.x + bend * direction} ${from.y}, ${to.x - bend * direction} ${to.y}, ${to.x} ${to.y}`;
}

function connectionToneClass(tone: CanvasConnection["tone"]): string {
  return styles[`connector${tone[0].toUpperCase()}${tone.slice(1)}` as keyof typeof styles] || "";
}

function NodeIcon({ type }: { type: NodeType }) {
  return <span className={`${styles.nodeIcon} ${NODE_TONE[type]}`} aria-hidden="true">{NODE_ICONS[type]}</span>;
}

function NodeCard({
  node,
  selected,
  onPointerDown,
  onResizeStart,
  onKeyDown,
  onVariantSelect,
}: {
  node: CanvasNode;
  selected: boolean;
  onPointerDown: (event: ReactPointerEvent<HTMLDivElement>, node: CanvasNode) => void;
  onResizeStart: (event: ReactPointerEvent<HTMLSpanElement>, node: CanvasNode, direction: ResizeDirection) => void;
  onKeyDown: (event: React.KeyboardEvent<HTMLDivElement>, node: CanvasNode) => void;
  onVariantSelect: (nodeId: string, variant: string) => void;
}) {
  if (node.type === "frame") {
    return <div className={styles.frameNode} style={{ left: node.x, top: node.y, width: node.width, height: node.height }} aria-label={node.title}><span>{node.title}</span></div>;
  }

  const cardClass = `${styles.nodeCard} ${NODE_TONE[node.type]} ${selected ? styles.nodeSelected : ""} ${node.type === "comment" ? styles.commentNode : ""}`;
  return (
    <div
      className={cardClass}
      data-v4-node="true"
      data-node-id={node.id}
      role="button"
      tabIndex={0}
      aria-label={`${NODE_LABEL[node.type]} : ${node.body || node.title}`}
      style={{ left: node.x, top: node.y, width: node.width, minHeight: node.height }}
      onPointerDown={(event) => onPointerDown(event, node)}
      onKeyDown={(event) => onKeyDown(event, node)}
    >
      {selected && <span className={styles.resizeHandleTopLeft} data-v4-resize="true" role="presentation" onPointerDown={(event) => onResizeStart(event, node, "top-left")} />}
      <div className={styles.nodeHeader}>
        <NodeIcon type={node.type} />
        <div className={styles.nodeHeading}>
          <span>{node.title}</span>
          {node.status && <small>{node.status}</small>}
        </div>
      </div>

      {node.type === "variants" && node.variants ? (
        <div className={styles.variantList}>
          {node.variants.map((variant) => (
            <button key={variant.label} type="button" className={styles.variantRow} onClick={(event) => { event.stopPropagation(); onVariantSelect(node.id, variant.label); }}>
              <span className={styles.variantLetter}>{variant.label.slice(-1)}</span>
              <span className={styles.variantCopy}><strong>{variant.label}</strong><small>{variant.body}</small></span>
              {variant.image && <Image src={variant.image} alt="" width={54} height={47} sizes="54px" />}
            </button>
          ))}
        </div>
      ) : node.type === "image" && node.previewImages?.length ? (
        <div className={styles.imageGrid}>
          {node.previewImages.slice(0, 9).map((src, index) => <Image key={`${src}-${index}`} src={src} alt="" width={58} height={42} sizes="58px" />)}
        </div>
      ) : node.type === "source" && node.image ? (
        <div className={styles.mediaRow}><div className={styles.nodeBodyCopy}><strong>{node.body}</strong><small>{node.meta}</small></div><Image src={node.image} alt="" width={84} height={72} sizes="84px" /></div>
      ) : node.type === "video" && node.image ? (
        <div className={styles.videoPreview}><Image src={node.image} alt="" width={250} height={116} sizes="250px" /><span className={styles.playButton}>▶</span><div className={styles.videoStrip}>{node.previewImages?.map((src, index) => <i key={`${src}-${index}`} style={{ backgroundImage: `url(${src})` }} />)}</div></div>
      ) : node.type === "capcut" && node.image ? (
        <div className={styles.capcutPreview}><Image src={node.image} alt="" width={250} height={132} sizes="250px" /><div className={styles.timeline}><i /><i /><i /><i /></div></div>
      ) : node.type === "comment" ? (
        <div className={styles.commentCopy}><strong>{node.body}</strong><small>{node.meta}</small></div>
      ) : (
        <p className={styles.nodeBody}>{node.body}</p>
      )}

      {node.type === "prompt" && node.prompt && <p className={styles.promptExcerpt}>{truncate(node.prompt, 158)}</p>}
      {node.type !== "variants" && node.type !== "comment" && node.meta && node.type !== "source" && <small className={styles.nodeMeta}>{node.meta}</small>}
      {(node.type === "image" || node.type === "video" || node.type === "capcut") && <small className={styles.nodeMeta}>{node.meta}</small>}
      {selected && <span className={styles.resizeHandleBottomRight} data-v4-resize="true" role="presentation" onPointerDown={(event) => onResizeStart(event, node, "bottom-right")} />}
    </div>
  );
}

function MiniMap({ nodes }: { nodes: CanvasNode[] }) {
  return (
    <div className={styles.minimap} aria-label="Mini-carte du canvas">
      {nodes.filter((node) => node.type !== "frame").map((node) => <span key={node.id} className={`${styles.minimapNode} ${NODE_TONE[node.type]}`} style={{ left: `${(node.x / WORLD_WIDTH) * 100}%`, top: `${(node.y / WORLD_HEIGHT) * 100}%`, width: `${Math.max(3, (node.width / WORLD_WIDTH) * 100)}%`, height: `${Math.max(2, (node.height / WORLD_HEIGHT) * 100)}%` }} />)}
      <span className={styles.minimapViewport} aria-hidden="true" />
    </div>
  );
}

function InspectorPreview({ node }: { node: CanvasNode }) {
  if (!node.image) return <div className={styles.inspectorEmptyMedia}><NodeIcon type={node.type} /><span>Aucun média associé</span></div>;
  return <div className={styles.inspectorImageWrap}><Image src={node.image} alt={node.body || node.title} width={315} height={190} sizes="315px" priority /></div>;
}

const CLIP_REVIEW_OPTIONS = [
  { key: "continuity", label: "Continuité du décor" },
  { key: "movement", label: "Mouvement naturel" },
  { key: "faces", label: "Visages et mains" },
  { key: "text", label: "Aucun texte ni logo" },
] as const;

const VARIANT_SCORES = [
  { label: "VARIANTE A", angle: "Curiosité", score: "8.5" },
  { label: "VARIANTE B", angle: "Clarté", score: "9.0" },
  { label: "VARIANTE C", angle: "Faisabilité", score: "8.0" },
];

function ClipReviewPanel({
  node,
  checks,
  playing,
  onTogglePlaying,
  onToggleCheck,
  onValidate,
  onReview,
}: {
  node: CanvasNode;
  checks: Record<string, boolean>;
  playing: boolean;
  onTogglePlaying: () => void;
  onToggleCheck: (key: string) => void;
  onValidate: () => void;
  onReview: () => void;
}) {
  return (
    <section className={styles.reviewPanel} aria-label="Contrôle du clip vidéo">
      <div className={styles.reviewPreview}>
        {node.image ? <Image src={node.image} alt={node.body || node.title} width={315} height={150} sizes="315px" /> : <NodeIcon type="video" />}
        <button type="button" className={styles.reviewPlay} onClick={onTogglePlaying} aria-label={playing ? "Mettre en pause" : "Lire le clip"}>{playing ? "Ⅱ" : "▶"}</button>
        <div className={styles.reviewScrubber}><i /><span /></div>
        <div className={styles.reviewTime}><span>00:00</span><strong>00:03</strong><span>00:05</span></div>
      </div>
      <div className={styles.reviewTransport}><button type="button" onClick={onTogglePlaying}>|◀</button><button type="button" onClick={onTogglePlaying}>{playing ? "Ⅱ" : "▶"}</button><button type="button" onClick={onTogglePlaying}>▶|</button><span>Contrôle image → vidéo</span></div>
      <div className={styles.reviewSectionTitle}>CONTRÔLE RAPIDE</div>
      <div className={styles.reviewChecklist}>{CLIP_REVIEW_OPTIONS.map((item) => <button type="button" key={item.key} className={checks[item.key] ? styles.reviewChecked : ""} aria-pressed={checks[item.key]} onClick={() => onToggleCheck(item.key)}><span>{checks[item.key] ? "✓" : "○"}</span>{item.label}</button>)}</div>
      <div className={styles.reviewActions}><button type="button" className={styles.reviewValidate} onClick={onValidate}>✓ Valider le clip</button><button type="button" className={styles.reviewRecheck} onClick={onReview}>⟳ Marquer à revoir</button></div>
    </section>
  );
}

function VariantComparePanel({
  variants,
  selectedVariant,
  onSelect,
  onChoose,
  onDuplicate,
  onCreate,
}: {
  variants: VariantPreview[];
  selectedVariant: string;
  onSelect: (variant: string) => void;
  onChoose: () => void;
  onDuplicate: () => void;
  onCreate: () => void;
}) {
  return (
    <section className={styles.comparePanel} aria-label="Comparaison des variantes">
      <div className={styles.comparePanelHeader}><span>COMPARER LES VARIANTES</span><small>3 angles éditoriaux</small></div>
      <div className={styles.compareCards}>{variants.map((variant) => { const score = VARIANT_SCORES.find((item) => item.label === variant.label); return <button type="button" key={variant.label} className={`${styles.compareCard} ${selectedVariant === variant.label ? styles.compareCardActive : ""}`} onClick={() => onSelect(variant.label)}>{variant.image ? <Image src={variant.image} alt="" width={94} height={48} sizes="94px" /> : <span className={styles.compareLetter}>{variant.label.slice(-1)}</span>}<strong>{score?.angle || variant.body}</strong><b>{score?.score || "—"}</b></button>; })}</div>
      <p className={styles.compareNote}>{selectedVariant} est prête à être comparée au clip et au prompt associés.</p>
      <button type="button" className={styles.compareChoose} onClick={onChoose}>✓ Choisir {selectedVariant}</button>
      <div className={styles.promptActions}><button type="button" onClick={onDuplicate}>▣ Dupliquer la variante</button><button type="button" onClick={onCreate}>＋ Nouvelle variante</button></div>
    </section>
  );
}

function VariantCompareOverlay({ node, selectedVariant, onSelect, onClose }: { node: CanvasNode; selectedVariant: string; onSelect: (variant: string) => void; onClose: () => void }) {
  if (!node.variants?.length) return null;
  return <div className={styles.compareOverlay} role="dialog" aria-label="Comparer les variantes"><div className={styles.compareOverlayHeader}><strong>COMPARER LES VARIANTES</strong><button type="button" onClick={onClose} aria-label="Fermer la comparaison">×</button></div><div className={styles.compareOverlayCards}>{node.variants.map((variant) => { const score = VARIANT_SCORES.find((item) => item.label === variant.label); return <button type="button" key={variant.label} className={styles.compareOverlayCard + (selectedVariant === variant.label ? " " + styles.compareOverlayActive : "")} aria-pressed={selectedVariant === variant.label} onClick={() => onSelect(variant.label)}><span className={styles.compareOverlayLetter}>{variant.label.slice(-1)}</span>{variant.image ? <Image src={variant.image} alt="" width={82} height={68} sizes="82px" /> : <span className={styles.compareOverlayPlaceholder}>▧</span>}<strong>{variant.label}</strong><small>{score?.angle || "Angle éditorial"}</small><b>{score?.score || "—"}</b>{selectedVariant === variant.label && <em>RECOMMANDÉE</em>}</button>; })}</div></div>;
}

function makeLibraryNode(type: LibraryItem["type"], project: ContentProductionProject, x: number, y: number): CanvasNode {
  const asset = assetAt(project, type === "image" || type === "video" ? 3 : 0);
  const copy: Record<LibraryItem["type"], { body: string; meta: string }> = {
    thought: { body: "Nouvelle pensée à développer", meta: "Capture libre" },
    question: { body: "Quelle question faut-il vérifier ?", meta: "À préciser" },
    observation: { body: "Observation à documenter", meta: "Fait ou signal" },
    hypothesis: { body: "Hypothèse à tester", meta: "À vérifier" },
    decision: { body: "Décision à prendre", meta: "Prochaine action" },
    niche: { body: project.niche || "Nouvelle niche", meta: "Classement" },
    subniche: { body: "Nouvelle sous-niche", meta: "Angle précis" },
    audience: { body: "Public à décrire", meta: "Persona" },
    tag: { body: "#nouveau-tag", meta: "Étiquette" },
    source: { body: "Nouvelle source à étudier", meta: "Lien ou fichier" },
    image: { body: "Image à rattacher", meta: "Asset original" },
    video: { body: "Clip à vérifier", meta: "Image → vidéo" },
    prompt: { body: "Prompt détaillé à écrire", meta: "Continuité · cadrage · physique" },
    scene: { body: "Nouvelle scène", meta: "Storyboard" },
    sound: { body: "Voix ou musique à vérifier", meta: "Licence à documenter" },
    publication: { body: "Canal de publication", meta: "Contrôle final" },
    channel: { body: "Ma chaîne à définir", meta: "Position éditoriale" },
    similar: { body: "Idée proche à comparer", meta: "Inspiration à transformer" },
    task: { body: "Prochaine action observable", meta: "À faire" },
    result: { body: "Résultat de l’expérience", meta: "Retour à documenter" },
    metric: { body: "Signal à observer après publication", meta: "Mesure" },
  };
  const item = copy[type];
  return {
    id: makeId(type), type, title: NODE_LABEL[type].toUpperCase(), body: item.body, meta: item.meta, x, y, width: 220, height: 122,
    image: type === "image" || type === "video" ? asset?.src : undefined,
    prompt: type === "prompt" ? asset?.prompt : undefined,
    status: "Nouveau",
  };
}

export default function ContentAtlasV4({
  embedded = false,
  projectId: controlledProjectId = "",
  onNavigate,
}: {
  embedded?: boolean;
  projectId?: string;
  onNavigate?: (next: Partial<StudioRoute>) => void;
} = {}) {
  const workspace = useProductionWorkspace();
  const projectOptions = workspace.projects.length ? workspace.projects : [fallbackProject];
  const preferredProject = projectOptions.find((item) => item.title.toLocaleLowerCase().includes("maison oubliée")) || projectOptions[0];
  const [projectId, setProjectId] = useState(controlledProjectId || preferredProject?.projectId || fallbackProject.projectId);
  const project = workspace.projects.find((item) => item.projectId === projectId) || projectOptions[0] || fallbackProject;
  const [nodes, setNodes] = useState<CanvasNode[]>(() => makeCanvasNodes(fallbackProject));
  const [connections, setConnections] = useState<CanvasConnection[]>(DEFAULT_CONNECTIONS);
  const [selectedId, setSelectedId] = useState("image-main");
  const [tool, setTool] = useState<ToolKey>("select");
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("details");
  const [leftTab, setLeftTab] = useState<"layers" | "library">("layers");
  const [activePage, setActivePage] = useState<CanvasPage>("Recherche");
  const [zoom, setZoom] = useState(.78);
  const [pan, setPan] = useState({ x: 38, y: 18 });
  const [canvasReady, setCanvasReady] = useState(false);
  const [linkSourceId, setLinkSourceId] = useState<string | null>(null);
  const [linkTargetId, setLinkTargetId] = useState<string | null>(null);
  const [linkRelation, setLinkRelation] = useState<LinkRelation>("Produit");
  const [selectedVariant, setSelectedVariant] = useState("VARIANTE B");
  const [showVariantCompare, setShowVariantCompare] = useState(false);
  const [clipPlaying, setClipPlaying] = useState(false);
  const [clipChecks, setClipChecks] = useState<Record<string, boolean>>({ continuity: true, movement: true, faces: false, text: false });
  const [history, setHistory] = useState<HistoryEvent[]>(DEFAULT_HISTORY);
  const [notice, setNotice] = useState("");
  const [mobileInspectorOpen, setMobileInspectorOpen] = useState(false);
  const canvasRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<{ id: string; offsetX: number; offsetY: number } | null>(null);
  const resizeRef = useRef<{ id: string; direction: ResizeDirection; startX: number; startY: number; x: number; y: number; width: number; height: number } | null>(null);
  const panRef = useRef<{ startX: number; startY: number; panX: number; panY: number } | null>(null);
  const nodesRef = useRef(nodes);
  const connectionsRef = useRef(connections);
  const noticeTimerRef = useRef<number | null>(null);
  const projectRef = useRef(project);
  const [undoStack, setUndoStack] = useState<Array<{ nodes: CanvasNode[]; connections: CanvasConnection[] }>>([]);
  const [redoStack, setRedoStack] = useState<Array<{ nodes: CanvasNode[]; connections: CanvasConnection[] }>>([]);
  const editCheckpointRef = useRef("");
  const storageKey = `content-atlas:${CANVAS_STORAGE_VERSION}:${project.projectId}`;

  useEffect(() => {
    projectRef.current = project;
  }, [project]);

  useEffect(() => {
    if (controlledProjectId && controlledProjectId !== projectId) {
      const timer = window.setTimeout(() => {
        setProjectId(controlledProjectId);
        setCanvasReady(false);
      }, 0);
      return () => window.clearTimeout(timer);
    }
  }, [controlledProjectId, projectId]);

  useEffect(() => {
    nodesRef.current = nodes;
    connectionsRef.current = connections;
  }, [connections, nodes]);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      if (cancelled) return;
      const saved = safeReadCanvas(storageKey);
      if (saved) {
        setNodes(saved.nodes);
        setConnections(saved.connections);
        setSelectedId((current) => saved.nodes.some((node) => node.id === current)
          ? current
          : saved.nodes.find((node) => node.type === "image")?.id || saved.nodes[0].id);
      } else {
        setNodes(makeCanvasNodes(projectRef.current));
        setConnections(DEFAULT_CONNECTIONS);
        setSelectedId("image-main");
      }
      setUndoStack([]);
      setRedoStack([]);
      setHistory(DEFAULT_HISTORY);
      setLinkSourceId(null);
      setLinkTargetId(null);
      setShowVariantCompare(false);
      setMobileInspectorOpen(false);
      setZoom(.78);
      setPan({ x: 38, y: 18 });
      setCanvasReady(true);
    }, 0);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [storageKey]);

  useEffect(() => {
    if (!canvasReady) return;
    try {
      localStorage.setItem(storageKey, JSON.stringify({ version: CANVAS_STORAGE_VERSION, nodes, connections }));
    } catch {
      window.setTimeout(() => setNotice("La disposition reste active, mais ne peut pas être sauvegardée dans ce navigateur."), 0);
    }
  }, [canvasReady, connections, nodes, storageKey]);

  const selectedNode = nodes.find((node) => node.id === selectedId);
  const variantsNode = nodes.find((node) => node.type === "variants");
  const nodeMap = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const selectedConnections = useMemo(() => connections.filter((connection) => connection.sourceId === selectedNode?.id || connection.targetId === selectedNode?.id), [connections, selectedNode?.id]);
  const pendingSource = linkSourceId ? nodeMap.get(linkSourceId) : undefined;
  const pendingTarget = linkTargetId ? nodeMap.get(linkTargetId) : undefined;
  const documentedPrompt = selectedNode?.prompt || (["image", "video", "prompt"].includes(selectedNode?.type || "") ? assetAt(project, 3)?.prompt || "" : "");

  function addHistory(title: string, detail: string, tone: HistoryEvent["tone"]) {
    const event: HistoryEvent = { id: makeId("history"), title, detail, time: "À l’instant", tone };
    setHistory((current) => [event, ...current].slice(0, 6));
  }

  function showNotice(message: string) {
    setNotice(message);
    if (noticeTimerRef.current !== null) window.clearTimeout(noticeTimerRef.current);
    noticeTimerRef.current = window.setTimeout(() => {
      noticeTimerRef.current = null;
      setNotice("");
    }, 2200);
  }

  useEffect(() => () => {
    if (noticeTimerRef.current !== null) window.clearTimeout(noticeTimerRef.current);
  }, []);

  const canvasPoint = useCallback((event: { clientX: number; clientY: number }) => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return { x: WORLD_WIDTH / 2, y: WORLD_HEIGHT / 2 };
    return { x: (event.clientX - rect.left - pan.x) / zoom, y: (event.clientY - rect.top - pan.y) / zoom };
  }, [pan.x, pan.y, zoom]);

  function handleCanvasPointerDown(event: ReactPointerEvent<HTMLDivElement>) {
    if ((event.target as HTMLElement).closest("[data-v4-node='true']")) return;
    if (tool === "hand" || event.button === 1) {
      panRef.current = { startX: event.clientX, startY: event.clientY, panX: pan.x, panY: pan.y };
      event.currentTarget.setPointerCapture(event.pointerId);
    } else if (tool === "select") {
      setSelectedId("");
    } else if (tool === "text" || tool === "card" || tool === "media" || tool === "comment") {
      const point = canvasPoint(event);
      const libraryType = tool === "media" ? "image" : "thought";
      const node = tool === "comment"
        ? { id: makeId("comment"), type: "comment" as const, title: "COMMENTAIRE", body: "Nouveau commentaire à préciser", meta: "À relire", x: point.x - 112, y: point.y - 46, width: 224, height: 92 }
        : makeLibraryNode(libraryType, project, point.x - 110, point.y - 60);
      if (tool === "text") node.title = "NOTE TEXTE";
      if (tool === "card") node.title = "NOUVELLE CARTE";
      checkpoint();
      setNodes((current) => [...current, node]);
      setSelectedId(node.id);
      setTool("select");
      addHistory("Carte ajoutée", `${node.title} · outil canvas`, "green");
      showNotice(`${node.title} ajouté au canvas.`);
    }
  }

  function handleNodePointerDown(event: ReactPointerEvent<HTMLDivElement>, node: CanvasNode) {
    event.stopPropagation();
    if (tool === "link") {
      if (!linkSourceId) {
        setLinkSourceId(node.id);
        setLinkTargetId(null);
        setSelectedId(node.id);
        setInspectorTab("details");
        showNotice("Choisis maintenant la carte de destination.");
      } else if (linkSourceId !== node.id) {
        setLinkTargetId(node.id);
        setSelectedId(node.id);
        setInspectorTab("details");
        showNotice("Choisis le type de relation, puis crée le lien.");
      }
      return;
    }
    setSelectedId(node.id);
    setInspectorTab("details");
    if (node.type === "variants") {
      setActivePage("Variantes");
      setShowVariantCompare(true);
    } else {
      setShowVariantCompare(false);
    }
    if (tool === "select") {
      checkpoint();
      const point = canvasPoint(event);
      dragRef.current = { id: node.id, offsetX: point.x - node.x, offsetY: point.y - node.y };
      event.currentTarget.setPointerCapture(event.pointerId);
    }
  }

  function handleNodeResizeStart(event: ReactPointerEvent<HTMLSpanElement>, node: CanvasNode, direction: ResizeDirection) {
    event.stopPropagation();
    checkpoint();
    const point = canvasPoint(event);
    resizeRef.current = { id: node.id, direction, startX: point.x, startY: point.y, x: node.x, y: node.y, width: node.width, height: node.height };
    canvasRef.current?.setPointerCapture(event.pointerId);
  }

  function handleCanvasPointerMove(event: ReactPointerEvent<HTMLDivElement>) {
    if (resizeRef.current) {
      const resize = resizeRef.current;
      const point = canvasPoint(event);
      const deltaX = point.x - resize.startX;
      const deltaY = point.y - resize.startY;
      setNodes((current) => current.map((node) => {
        if (node.id !== resize.id) return node;
        if (resize.direction === "top-left") {
          const right = resize.x + resize.width;
          const bottom = resize.y + resize.height;
          const nextX = Math.max(0, Math.min(right - 170, resize.x + deltaX));
          const nextY = Math.max(0, Math.min(bottom - 88, resize.y + deltaY));
          return { ...node, x: nextX, y: nextY, width: Math.min(520, right - nextX), height: Math.min(520, bottom - nextY) };
        }
        return { ...node, width: Math.min(520, Math.max(170, Math.min(WORLD_WIDTH - resize.x, resize.width + deltaX))), height: Math.min(520, Math.max(88, Math.min(WORLD_HEIGHT - resize.y, resize.height + deltaY))) };
      }));
    } else if (dragRef.current) {
      const point = canvasPoint(event);
      const drag = dragRef.current;
      setNodes((current) => current.map((node) => node.id === drag.id ? { ...node, x: Math.max(0, Math.min(WORLD_WIDTH - node.width, point.x - drag.offsetX)), y: Math.max(0, Math.min(WORLD_HEIGHT - node.height, point.y - drag.offsetY)) } : node));
    } else if (panRef.current) {
      const current = panRef.current;
      setPan({ x: current.panX + event.clientX - current.startX, y: current.panY + event.clientY - current.startY });
    }
  }

  function handleCanvasPointerUp() {
    if (resizeRef.current) addHistory("Carte redimensionnée", "Taille sauvegardée dans le canvas local", "purple");
    if (dragRef.current) addHistory("Carte déplacée", "Position sauvegardée dans le canvas local", "purple");
    resizeRef.current = null;
    dragRef.current = null;
    panRef.current = null;
  }

  function handleWheel(event: ReactWheelEvent<HTMLDivElement>) {
    event.preventDefault();
    setZoom((current) => Math.max(.42, Math.min(1.2, current + (event.deltaY > 0 ? -.05 : .05))));
  }

  function addLibraryNode(type: LibraryItem["type"]) {
    const point = canvasPoint({ clientX: (canvasRef.current?.getBoundingClientRect().left || 0) + (canvasRef.current?.clientWidth || 800) / 2, clientY: (canvasRef.current?.getBoundingClientRect().top || 0) + (canvasRef.current?.clientHeight || 600) / 2 });
    const draft = makeLibraryNode(type, project, 0, 0);
    const position = findOpenPosition(nodes, point.x - draft.width / 2, point.y - draft.height / 2, draft.width, draft.height);
    const node = { ...draft, ...position };
    checkpoint();
    setNodes((current) => [...current, node]);
    setSelectedId(node.id);
    setTool("select");
    addHistory("Carte ajoutée", `${node.title} · bibliothèque`, "green");
    showNotice(`${node.title} ajouté au canvas.`);
  }

  function createPendingLink() {
    if (!linkSourceId || !linkTargetId) return;
    const source = nodeMap.get(linkSourceId);
    const target = nodeMap.get(linkTargetId);
    if (!source || !target) return;
    const exists = connections.some((connection) => connection.sourceId === linkSourceId && connection.targetId === linkTargetId);
    if (exists) {
      showNotice("Ce lien existe déjà sur le canvas.");
      return;
    }
    checkpoint();
    const tone = linkRelation === "Référence" ? "ink" : linkRelation === "Inspire" ? "orange" : "purple";
    setConnections((current) => [...current, { id: makeId("connection"), sourceId: linkSourceId, targetId: linkTargetId, tone, relation: linkRelation }]);
    addHistory("Lien créé", `${source.title} → ${target.title} · ${linkRelation}`, "purple");
    setLinkSourceId(null);
    setLinkTargetId(null);
    setTool("select");
    showNotice(`Lien « ${linkRelation} » ajouté au canvas.`);
  }

  function updateSelected(patch: Partial<CanvasNode>) {
    if (!selectedNode) return;
    const field = Object.keys(patch)[0] || "unknown";
    const editKey = `${selectedNode.id}:${field}`;
    if (editCheckpointRef.current !== editKey) {
      checkpoint();
      editCheckpointRef.current = editKey;
    }
    setNodes((current) => current.map((node) => node.id === selectedNode.id ? { ...node, ...patch } : node));
  }

  function handleVariantSelect(nodeId: string, variant: string) {
    setSelectedId(nodeId);
    setSelectedVariant(variant);
    setShowVariantCompare(true);
    setInspectorTab("details");
    addHistory("Variante sélectionnée", `${variant} · prête à comparer`, "orange");
    showNotice(`${variant} sélectionnée.`);
  }

  function toggleClipCheck(key: string) {
    setClipChecks((current) => ({ ...current, [key]: !current[key] }));
  }

  function validateClip() {
    updateSelected({ status: "Validé" });
    addHistory("Clip validé", "Contrôle rapide terminé · prêt pour CapCut", "green");
    showNotice("Clip validé pour le montage.");
  }

  function markClipForReview() {
    updateSelected({ status: "À vérifier" });
    addHistory("Clip à revoir", "Un contrôle supplémentaire est requis", "orange");
    showNotice("Clip marqué à revoir.");
  }

  function chooseVariant() {
    updateSelected({ status: "Choisie", variant: selectedVariant });
    addHistory("Variante choisie", `${selectedVariant} · angle retenu pour le prochain clip`, "green");
    showNotice(`${selectedVariant} choisie pour la production.`);
  }

  function duplicateSelectedVariant() {
    if (!variantsNode?.variants?.length) return;
    const base = variantsNode.variants.find((variant) => variant.label === selectedVariant) || variantsNode.variants.at(-1)!;
    const existing = new Set(variantsNode.variants.map((variant) => variant.label));
    const nextLetter = ["D", "E", "F", "G"].find((letter) => !existing.has(`VARIANTE ${letter}`));
    if (!nextLetter) {
      showNotice("Le nombre de variantes locales est atteint.");
      return;
    }
    const next = { ...base, label: `VARIANTE ${nextLetter}`, body: `Copie à ajuster · ${base.body}` };
    checkpoint();
    setNodes((current) => current.map((node) => node.id === variantsNode.id ? { ...node, height: node.height + 84, variants: [...(node.variants || []), next] } : node));
    setSelectedVariant(next.label);
    addHistory("Variante dupliquée", `${next.label} · copie de ${base.label}`, "purple");
    showNotice(`${next.label} créée.`);
  }

  function createNewVariant() {
    duplicateSelectedVariant();
  }

  async function copyPrompt() {
    if (!documentedPrompt.trim()) {
      showNotice("Aucun prompt associé à cette carte.");
      return;
    }
    try {
      await navigator.clipboard.writeText(documentedPrompt);
      showNotice("Prompt copié.");
    } catch {
      showNotice("La copie automatique n’est pas disponible.");
    }
  }

  function downloadImage() {
    if (!selectedNode?.image) {
      showNotice(selectedNode?.type === "video" ? "Aucun clip à télécharger pour cette carte." : "Aucune image à télécharger pour cette carte.");
      return;
    }
    if (selectedNode.type === "video") {
      showNotice("Aucun clip local n’est encore généré : l’image source reste disponible dans la carte Image.");
      return;
    }
    const link = document.createElement("a");
    link.href = selectedNode.image;
    link.download = selectedNode.image.split("/").pop() || "asset-content-atlas.png";
    document.body.appendChild(link);
    link.click();
    link.remove();
    showNotice("Téléchargement de l’image lancé.");
  }

  async function shareCanvas() {
    try {
      await navigator.clipboard.writeText(window.location.href);
      showNotice("Lien local du canvas copié.");
    } catch {
      showNotice("Le lien local est disponible dans la barre d’adresse.");
    }
  }

  const fitCanvas = useCallback(() => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return;
    const visibleNodes = nodesRef.current.filter((node) => node.type !== "frame");
    if (!visibleNodes.length) return;
    const minX = Math.min(...visibleNodes.map((node) => node.x));
    const minY = Math.min(...visibleNodes.map((node) => node.y));
    const maxX = Math.max(...visibleNodes.map((node) => node.x + node.width));
    const maxY = Math.max(...visibleNodes.map((node) => node.y + node.height));
    const nextZoom = Math.max(.42, Math.min(.9, Math.min((rect.width - 60) / (maxX - minX), (rect.height - 70) / (maxY - minY))));
    setZoom(nextZoom);
    setPan({ x: (rect.width - (maxX - minX) * nextZoom) / 2 - minX * nextZoom, y: (rect.height - (maxY - minY) * nextZoom) / 2 - minY * nextZoom });
  }, []);

  useEffect(() => {
    if (!canvasReady) return;
    const frameId = window.requestAnimationFrame(() => fitCanvas());
    return () => window.cancelAnimationFrame(frameId);
  }, [canvasReady, fitCanvas, projectId]);

  function resetLinks() {
    if (!window.confirm("Réinitialiser toutes les relations du canvas ? Les liens ajoutés ou retirés seront remplacés par les relations initiales.")) return;
    checkpoint();
    setConnections(DEFAULT_CONNECTIONS);
    setLinkSourceId(null);
    setLinkTargetId(null);
    showNotice("Les liens de démonstration ont été réinitialisés.");
  }

  function handlePageSelect(label: CanvasPage) {
    setActivePage(label);
    setTool("select");
    setLinkSourceId(null);
    setLinkTargetId(null);
    const page = PAGE_OPTIONS.find((item) => item.label === label);
    const focusNode = page ? nodes.find((node) => node.id === page.focusId) : undefined;
    if (focusNode) {
      setSelectedId(focusNode.id);
      setInspectorTab("details");
    }
    if (label === "Variantes") {
      setSelectedId("variants-main");
      setSelectedVariant("VARIANTE B");
      setShowVariantCompare(true);
      setInspectorTab("details");
      return;
    }
    setShowVariantCompare(false);
    setSelectedId(page?.focusId || "image-main");
    setInspectorTab("details");
  }

  function handleNodeKeyDown(event: React.KeyboardEvent<HTMLDivElement>, node: CanvasNode) {
    if ((event.key === "Delete" || event.key === "Backspace") && node.type !== "frame") {
      event.preventDefault();
      checkpoint();
      setNodes((current) => current.filter((item) => item.id !== node.id));
      setConnections((current) => current.filter((connection) => connection.sourceId !== node.id && connection.targetId !== node.id));
      setSelectedId("");
      setShowVariantCompare(false);
      addHistory("Carte supprimée", `${node.title} · liens associés retirés`, "orange");
      showNotice(`${node.title} supprimé du canvas.`);
      return;
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      setSelectedId(node.id);
      setInspectorTab("details");
      if (node.type === "variants") {
        setActivePage("Variantes");
        setShowVariantCompare(true);
      } else {
        setShowVariantCompare(false);
      }
    }
  }

  function checkpoint() {
    setUndoStack((current) => [...current, { nodes: nodesRef.current, connections: connectionsRef.current }].slice(-30));
    setRedoStack([]);
  }

  function undoCanvas() {
    const previous = undoStack.at(-1);
    if (!previous) return;
    setRedoStack((current) => [...current, { nodes: nodesRef.current, connections: connectionsRef.current }].slice(-30));
    setNodes(previous.nodes);
    setConnections(previous.connections);
    setUndoStack((current) => current.slice(0, -1));
    setSelectedId(previous.nodes.find((node) => node.type === "image")?.id || previous.nodes[0]?.id || "");
    showNotice("Dernière action annulée.");
  }

  function redoCanvas() {
    const next = redoStack.at(-1);
    if (!next) return;
    setUndoStack((current) => [...current, { nodes: nodesRef.current, connections: connectionsRef.current }].slice(-30));
    setNodes(next.nodes);
    setConnections(next.connections);
    setRedoStack((current) => current.slice(0, -1));
    setSelectedId(next.nodes.find((node) => node.type === "image")?.id || next.nodes[0]?.id || "");
    showNotice("Action rétablie.");
  }

  return (
    <main className={`${styles.app} ${embedded ? "atlas-embedded" : ""} ${embedded && mobileInspectorOpen ? "atlas-inspector-open" : ""}`}>
      {embedded ? (
        <StudioContextBarSurface surface="atlas">
          <span className="studio-contextbar-label"><small>CANVAS ACTIF</small><strong>Idée · sources · clips</strong></span>
          <div className="studio-contextbar-toolset" aria-label="Outils du canvas">{TOOL_OPTIONS.map((option) => <button key={option.key} type="button" className={tool === option.key ? "active" : ""} onClick={() => { setTool(option.key); setLinkSourceId(null); setLinkTargetId(null); }} aria-label={option.label} aria-pressed={tool === option.key}>{option.icon}</button>)}</div>
          <button type="button" className="studio-contextbar-icon" aria-label="Annuler" disabled={!undoStack.length} onClick={undoCanvas}>↶</button>
          <button type="button" className="studio-contextbar-icon" aria-label="Rétablir" disabled={!redoStack.length} onClick={redoCanvas}>↷</button>
          <span className="studio-contextbar-zoom">{Math.round(zoom * 100)}%</span>
          <button type="button" className="studio-contextbar-icon" onClick={fitCanvas} aria-label="Ajuster le canvas">⛶</button>
          <span className="studio-contextbar-spacer" />
          <button type="button" className="studio-contextbar-action" onClick={() => showNotice("Recherche locale : utilise les cartes du canvas.")}>Rechercher</button>
          <button type="button" className="studio-contextbar-action" onClick={shareCanvas}>Partager</button>
          <details className="studio-contextbar-menu">
            <summary className="studio-contextbar-action" aria-label="Plus d’actions">Actions <span aria-hidden="true">⌄</span></summary>
            <div className="studio-contextbar-menu-panel"><button type="button" className="studio-contextbar-menu-action studio-contextbar-danger" onClick={resetLinks}>Réinitialiser les liens</button></div>
          </details>
        </StudioContextBarSurface>
      ) : null}
      <header className={styles.topbar}>
        {!embedded ? <div className={styles.brand}><span className={styles.brandMark}>⬡</span><span><strong>CONTENT ATLAS · V4</strong><small>CANVAS MULTIMÉDIA LOCAL</small></span></div> : <div className="atlas-embedded-label">Canvas lié au projet actif</div>}
        {!embedded ? <div className={styles.projectSelect}><span>PROJET ACTIF</span><select value={projectId} onChange={(event) => { setProjectId(event.target.value); setCanvasReady(false); onNavigate?.({ environment: "atlas", projectId: event.target.value }); }} aria-label="Projet actif">{projectOptions.map((item) => <option key={item.projectId} value={item.projectId}>{item.title}</option>)}</select></div> : null}
        <div className={styles.topTools} role="toolbar" aria-label="Outils du canvas">{TOOL_OPTIONS.map((option) => <button key={option.key} type="button" className={`${styles.topToolButton} ${tool === option.key ? styles.toolActive : ""}`} title={option.label} aria-label={option.label} aria-pressed={tool === option.key} onClick={() => { setTool(option.key); setLinkSourceId(null); setLinkTargetId(null); }}>{option.icon}</button>)}<span className={styles.toolbarDivider} /><button type="button" className={styles.topToolButton} title="Annuler" aria-label="Annuler" disabled={!undoStack.length} onClick={undoCanvas}>↶</button><button type="button" className={styles.topToolButton} title="Rétablir" aria-label="Rétablir" disabled={!redoStack.length} onClick={redoCanvas}>↷</button><span className={styles.topZoomReadout}>{Math.round(zoom * 100)}%</span></div>
        <nav className={styles.topActions} aria-label="Actions du canvas"><span className={styles.localStatus}><i /> Médias locaux · projet actif</span><button type="button" className={styles.searchButton} onClick={() => showNotice("Recherche locale : utilise les cartes du canvas.")} aria-label="Rechercher">⌕ <span>Rechercher</span><kbd>⌘ K</kbd></button><button type="button" className={styles.helpButton} onClick={() => showNotice("Astuce : utilise l’outil main pour déplacer le canvas.")} aria-label="Aide">?</button><button type="button" className={styles.shareButton} onClick={shareCanvas}>♧ Partager</button></nav>
      </header>

      <section className={styles.workspace}>
        <aside className={styles.leftPanel} aria-label="Calques et bibliothèque">
          <div className={styles.panelTabs}><button type="button" className={leftTab === "layers" ? styles.tabActive : ""} onClick={() => setLeftTab("layers")}>CALQUES</button><button type="button" className={leftTab === "library" ? styles.tabActive : ""} onClick={() => setLeftTab("library")}>BIBLIOTHÈQUE</button></div>
          {leftTab === "layers" ? (
            <div className={styles.layersPanel}>
              <div className={styles.panelSectionHeader}><span>Pages</span><button type="button" aria-label="Ajouter une page">＋</button></div>
              {PAGE_OPTIONS.map(({ label, icon }) => <button key={label} type="button" className={`${styles.pageRow} ${activePage === label ? styles.pageActive : ""}`} onClick={() => handlePageSelect(label)}><span>{icon}</span>{label}</button>)}
              <div className={styles.layerTree}><span className={styles.layerTitle}>OBJETS DU CANVAS</span>{nodes.filter((node) => node.type !== "frame").slice().reverse().map((node) => <button key={node.id} type="button" className={`${styles.layerRow} ${selectedId === node.id ? styles.layerSelected : ""}`} onClick={() => { setSelectedId(node.id); setInspectorTab("details"); if (node.type === "variants") { setActivePage("Variantes"); setShowVariantCompare(true); } else { setShowVariantCompare(false); } }}><NodeIcon type={node.type} /><span>{node.title || NODE_LABEL[node.type]}</span></button>)}</div>
            </div>
          ) : (
            <div className={styles.libraryPanel}>{LIBRARY_GROUPS.map((group) => <div key={group.title} className={styles.libraryGroup}><div className={styles.libraryGroupTitle}>{group.title}<span>⌄</span></div>{group.items.map((item) => <button key={item.type} type="button" className={styles.libraryItem} onClick={() => addLibraryNode(item.type)}><span className={`${styles.libraryIcon} ${NODE_TONE[item.type]}`}>{item.icon}</span><span>{item.label}</span><small>＋</small></button>)}</div>)}<div className={styles.libraryHint}>Glisse ou clique sur un bloc pour l’ajouter au canvas.</div></div>
          )}
          <div className={styles.leftFooter}><span><i /> Projet chargé depuis D1</span><small>Canvas enregistré localement · 0 €</small>{onNavigate ? <><button type="button" onClick={() => onNavigate({ environment: "idea", projectId, ideaId: project.origin?.ideaId || "" })}>← Arbre de pensée V3</button><button type="button" onClick={() => onNavigate({ environment: "production", projectId })}>← Studio de production V2</button></> : <><a href="/v3">← Arbre de pensée V3</a><a href="/v2">← Studio de production V2</a></>}</div>
        </aside>

        <section className={styles.canvasArea} ref={canvasRef} onPointerDown={handleCanvasPointerDown} onPointerMove={handleCanvasPointerMove} onPointerUp={handleCanvasPointerUp} onPointerCancel={handleCanvasPointerUp} onWheel={handleWheel} aria-label="Canvas infini Content Atlas V4">
          <div className={styles.canvasRecenter}><button type="button" onClick={() => selectedNode && setPan({ x: 250 - selectedNode.x * zoom, y: 220 - selectedNode.y * zoom })} title="Recentrer la sélection" aria-label="Recentrer la sélection">⌖</button></div>
         <div className={styles.canvasHint}>{linkSourceId ? "Lien actif · sélectionne la carte de destination" : "Canvas libre · clique une carte pour l’inspecter, fais-la glisser pour la déplacer"}</div>
          {showVariantCompare && variantsNode && <VariantCompareOverlay node={variantsNode} selectedVariant={selectedVariant} onSelect={(variant) => { setSelectedVariant(variant); setSelectedId("variants-main"); setInspectorTab("details"); }} onClose={() => setShowVariantCompare(false)} />}
         <div className={styles.canvasGrid} aria-hidden="true" />
          <div className={styles.world} style={{ width: WORLD_WIDTH, height: WORLD_HEIGHT, transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }}>
            <svg className={styles.connectors} width={WORLD_WIDTH} height={WORLD_HEIGHT} viewBox={`0 0 ${WORLD_WIDTH} ${WORLD_HEIGHT}`} aria-label="Connexions entre les cartes">
              <defs><marker id="atlas-arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M 0 0 L 8 4 L 0 8 z" fill="currentColor" /></marker></defs>
              {pendingSource && pendingTarget && <path className={`${styles.connector} ${styles.connectorDotted} ${styles.connectorDraft}`} d={connectionPath(pendingSource, pendingTarget)} markerEnd="url(#atlas-arrow)" aria-label="Lien en préparation" />}
              {connections.map((connection) => { const source = nodeMap.get(connection.sourceId); const target = nodeMap.get(connection.targetId); if (!source || !target) return null; return <path key={connection.id} className={`${styles.connector} ${connectionToneClass(connection.tone)} ${selectedConnections.some((item) => item.id === connection.id) ? styles.connectorSelected : ""}`} d={connectionPath(source, target)} markerEnd="url(#atlas-arrow)" onClick={(event) => { event.stopPropagation(); setSelectedId(source.id); setInspectorTab("links"); }} />; })}
            </svg>
            {nodes.map((node) => <NodeCard key={node.id} node={node} selected={selectedId === node.id} onPointerDown={handleNodePointerDown} onResizeStart={handleNodeResizeStart} onKeyDown={handleNodeKeyDown} onVariantSelect={handleVariantSelect} />)}
          </div>
          <div className={styles.canvasControls}><MiniMap nodes={nodes} /><div className={styles.zoomControls}><button type="button" onClick={() => setTool("hand")} title="Déplacer le canvas" aria-label="Déplacer le canvas">✋</button><button type="button" onClick={() => setZoom((current) => Math.max(.42, current - .08))} aria-label="Réduire le zoom">−</button><strong>{Math.round(zoom * 100)}%</strong><button type="button" onClick={() => setZoom((current) => Math.min(1.2, current + .08))} aria-label="Augmenter le zoom">＋</button><button type="button" onClick={fitCanvas} title="Ajuster le canvas" aria-label="Ajuster le canvas">⛶</button><button type="button" onClick={resetLinks} title="Réinitialiser les liens" aria-label="Réinitialiser les liens">↻</button>{embedded ? <button type="button" onClick={() => setMobileInspectorOpen((current) => !current)} title="Afficher l’inspecteur" aria-label={mobileInspectorOpen ? "Fermer l’inspecteur" : "Afficher l’inspecteur"}>{mobileInspectorOpen ? "×" : "⌁"}</button> : null}</div></div>
          <div className={styles.canvasFooter}><span><i /> {nodes.filter((node) => node.type !== "frame").length} cartes · {connections.length} liens</span><span>⌘ K · rechercher</span></div>
        </section>

        <aside className={styles.inspector} aria-label="Inspecteur de l’objet sélectionné">
          <div className={styles.inspectorTabs}><button type="button" className={inspectorTab === "details" ? styles.tabActive : ""} onClick={() => setInspectorTab("details")}>DÉTAILS</button><button type="button" className={inspectorTab === "links" ? styles.tabActive : ""} onClick={() => setInspectorTab("links")}>LIENS <b>{selectedConnections.length}</b></button><button type="button" className={inspectorTab === "history" ? styles.tabActive : ""} onClick={() => setInspectorTab("history")}>HISTORIQUE</button>{embedded ? <button type="button" onClick={() => setMobileInspectorOpen(false)} aria-label="Fermer l’inspecteur">×</button> : null}</div>
          {selectedNode ? (
            inspectorTab === "details" ? (
              <div className={styles.inspectorContent}>
                <div className={styles.inspectorHeading}>{linkSourceId ? <><span className={styles.historyGlyph}>⌁</span><div><span>LIEN EN COURS</span><h2>{linkTargetId ? "Relation à créer" : "Choisir une destination"}</h2></div></> : <><NodeIcon type={selectedNode.type} /><div><span>{NODE_LABEL[selectedNode.type].toUpperCase()} · SÉLECTIONNÉ</span><h2>{selectedNode.type === "variants" ? selectedVariant : selectedNode.title}</h2></div></>}</div>
                {linkSourceId && <div className={styles.activeLinkPanel}><div className={styles.activeLinkHeader}><strong>⌁ LIEN EN COURS</strong><small>Relie deux cartes du canvas avec une relation éditoriale.</small></div><div className={styles.linkEndpoints}><span>{nodeMap.get(linkSourceId)?.title || "Carte source"}</span><b>→</b><span className={linkTargetId ? styles.linkEndpointReady : ""}>{linkTargetId ? nodeMap.get(linkTargetId)?.title || "Destination" : "Sélectionne une destination"}</span></div><label>TYPE DE RELATION<select value={linkRelation} onChange={(event) => setLinkRelation(event.target.value as LinkRelation)} aria-label="Type de relation"><option>Inspire</option><option>Produit</option><option>Référence</option></select></label><button type="button" className={styles.primarySmall} disabled={!linkTargetId} onClick={createPendingLink}>Créer le lien</button><button type="button" onClick={() => { setLinkSourceId(null); setLinkTargetId(null); setTool("select"); showNotice("Création du lien annulée."); }}>Annuler</button></div>}
                {linkSourceId && <div className={styles.linkSelectedLabel}>ÉLÉMENT SÉLECTIONNÉ</div>}
                {selectedNode.type !== "video" && selectedNode.type !== "variants" && <InspectorPreview node={selectedNode} />}
                {selectedNode.type === "variants" && selectedNode.variants?.find((variant) => variant.label === selectedVariant)?.image && <div className={styles.inspectorImageWrap}><Image src={selectedNode.variants.find((variant) => variant.label === selectedVariant)?.image || ""} alt={selectedVariant} width={315} height={190} sizes="315px" priority /></div>}
                {selectedNode.type === "video" && <ClipReviewPanel node={selectedNode} checks={clipChecks} playing={clipPlaying} onTogglePlaying={() => setClipPlaying((current) => !current)} onToggleCheck={toggleClipCheck} onValidate={validateClip} onReview={markClipForReview} />}
                {selectedNode.type === "variants" && <VariantComparePanel variants={selectedNode.variants || []} selectedVariant={selectedVariant} onSelect={(variant) => { setSelectedVariant(variant); showNotice(`${variant} sélectionnée pour comparaison.`); }} onChoose={chooseVariant} onDuplicate={duplicateSelectedVariant} onCreate={createNewVariant} />}
                  <div className={styles.fieldGrid}><label>Étape<input value={selectedNode.step || NODE_LABEL[selectedNode.type]} onChange={(event) => updateSelected({ step: event.target.value })} /></label><label>Statut<select value={selectedNode.status || "À vérifier"} onChange={(event) => updateSelected({ status: event.target.value })}><option>À vérifier</option><option>Documenté</option><option>Prêt</option><option>Validé</option><option>Choisie</option><option>À préparer</option></select></label><label>Variante<input value={selectedNode.variant || "V2"} onChange={(event) => updateSelected({ variant: event.target.value })} /></label></div>
                  <details className={styles.advancedEditor}><summary>ÉDITION AVANCÉE</summary><label className={styles.inspectorLabel}>NOM DE LA CARTE<input value={selectedNode.title} onChange={(event) => updateSelected({ title: event.target.value })} /></label><label className={styles.inspectorLabel}>CONTENU<textarea value={selectedNode.body} onChange={(event) => updateSelected({ body: event.target.value })} rows={3} /></label><label className={styles.inspectorLabel}>FICHIER<input value={selectedNode.image?.split("/").pop() || "Aucun fichier"} readOnly /></label></details>
                  <div className={styles.promptBlock}><span>PROMPT ASSOCIÉ</span><textarea aria-label="Prompt associé" placeholder="Aucun prompt associé à cette carte." value={documentedPrompt} onChange={(event) => updateSelected({ prompt: event.target.value })} rows={8} /><div className={styles.promptActions}><button type="button" disabled={!documentedPrompt.trim()} onClick={copyPrompt}>▣ Copier le prompt</button>{selectedNode.image && <button type="button" className={styles.primarySmall} onClick={downloadImage}>↓ {selectedNode.type === "video" ? "Image source" : "Télécharger l’image"}</button>}</div></div>
                  <div className={styles.relationsBlock}><div className={styles.inspectorSubhead}><span>RELATIONS</span><button type="button" onClick={() => { setTool("link"); setLinkSourceId(selectedNode.id); setLinkTargetId(null); showNotice("Sélectionne une carte de destination."); }}>＋</button></div><div className={styles.relationChips}>{(selectedNode.relations || selectedConnections.map((connection) => nodeMap.get(connection.sourceId === selectedNode.id ? connection.targetId : connection.sourceId)?.title).filter((value): value is string => Boolean(value))).map((relation) => <span key={relation}>{relation}</span>)}{!selectedNode.relations?.length && !selectedConnections.length && <small>Aucun lien documenté.</small>}</div></div>
                  <div className={styles.metadata}><span>MÉTADONNÉES</span><dl><div><dt>Format</dt><dd>{selectedNode.type === "video" ? "MP4" : selectedNode.image ? "JPG / WEBP" : "Texte éditable"}</dd></div><div><dt>Dimensions</dt><dd>{selectedNode.image ? "1920 × 1080" : "—"}</dd></div><div><dt>Taille</dt><dd>{selectedNode.image ? "1.2 Mo" : "—"}</dd></div><div><dt>Créée le</dt><dd>02 sept. 2026 · 09:41</dd></div><div><dt>Créée par</dt><dd>Projet local</dd></div><div><dt>Position</dt><dd>{Math.round(selectedNode.x)} × {Math.round(selectedNode.y)}</dd></div></dl><div className={styles.provenance}><strong>PROVENANCE</strong><span>Création originale · Médias traités localement</span></div></div>
              </div>
            ) : inspectorTab === "links" ? (
              <div className={styles.inspectorContent}><div className={styles.inspectorHeading}><NodeIcon type={selectedNode.type} /><div><span>RELATIONS DE LA CARTE</span><h2>{selectedNode.title}</h2></div></div><p className={styles.inspectorIntro}>Chaque lien garde une relation éditable entre une pensée, un asset et une étape de production.</p><div className={styles.connectionList}>{selectedConnections.map((connection) => { const otherId = connection.sourceId === selectedNode.id ? connection.targetId : connection.sourceId; const other = nodeMap.get(otherId); if (!other) return null; return <button type="button" key={connection.id} onClick={() => setSelectedId(other.id)}><span className={styles.connectionDirection}>{connection.sourceId === selectedNode.id ? "→" : "←"}</span><span><strong>{other.title}</strong><small>{connection.relation || "Référence"} · {other.body}</small></span><b>ouvrir</b></button>; })}{!selectedConnections.length && <div className={styles.emptyState}>Aucun lien sur cette carte. Active l’outil lien puis sélectionne une carte source et une destination.</div>}</div><button type="button" className={styles.outlineAction} onClick={() => { setTool("link"); showNotice("Sélectionne une carte source puis une destination."); }}>⌁ Créer un nouveau lien</button></div>
            ) : (
              <div className={styles.inspectorContent}><div className={styles.inspectorHeading}><span className={styles.historyGlyph}>◷</span><div><span>JOURNAL LOCAL</span><h2>Historique du canvas</h2></div></div><div className={styles.historyList}>{history.map((event) => <div key={event.id} className={styles.historyItem}><i className={styles[`history${event.tone[0].toUpperCase()}${event.tone.slice(1)}` as keyof typeof styles]} /><div><strong>{event.title}</strong><small>{event.detail}</small><em>{event.time}</em></div></div>)}</div><p className={styles.inspectorIntro}>Les positions, liens et cartes ajoutées sont enregistrés localement dans une version dédiée du canvas.</p></div>
            )
          ) : <div className={styles.emptyInspector}><span>⌖</span><h2>Aucune sélection</h2><p>Sélectionne une carte sur le canvas pour ouvrir ses détails.</p></div>}
        </aside>
      </section>
      {notice && <div className={styles.toast} role="status">{notice}</div>}
      <div className={styles.syncBadge}><i /> {workspace.hydrated ? "Projet synchronisé" : "Ouverture du projet…"} · 0 €</div>
    </main>
  );
}
