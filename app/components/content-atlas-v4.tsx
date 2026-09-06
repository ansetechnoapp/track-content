"use client";

import {
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type PointerEvent as ReactPointerEvent,
} from "react";
import Image from "next/image";
import { RENOVATION_VIDEO_ASSETS } from "../domain/renovation-video-prompts";

type Tool = "select" | "hand" | "link" | "text" | "card" | "media" | "comment";
type LeftTab = "layers" | "library";
type InspectorTab = "details" | "links" | "history";
type AtlasKind =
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
  | "variants"
  | "clip"
  | "montage"
  | "comment";
type LinkType = "Inspire" | "Produit" | "Référence" | "Flux";

type AtlasNode = {
  id: string;
  kind: AtlasKind;
  title: string;
  body: string;
  x: number;
  y: number;
  w: number;
  h: number;
  status?: "prêt" | "à vérifier" | "validée" | "en cours" | "en comparaison";
  src?: string;
  prompt?: string;
  meta?: string;
};

type AtlasLink = {
  id: string;
  from: string;
  to: string;
  type: LinkType;
};

type HistoryEntry = { time: string; text: string };

const asset04 = RENOVATION_VIDEO_ASSETS[3];
const asset01 = RENOVATION_VIDEO_ASSETS[0];

const NODE_LIBRARY: Array<{ kind: AtlasKind; label: string; group: "Réfléchir" | "Classer" | "Produire"; icon: string }> = [
  { kind: "thought", label: "Pensée", group: "Réfléchir", icon: "✎" },
  { kind: "question", label: "Question", group: "Réfléchir", icon: "?" },
  { kind: "observation", label: "Observation", group: "Réfléchir", icon: "◉" },
  { kind: "hypothesis", label: "Hypothèse", group: "Réfléchir", icon: "△" },
  { kind: "decision", label: "Décision", group: "Réfléchir", icon: "✓" },
  { kind: "niche", label: "Niche", group: "Classer", icon: "◎" },
  { kind: "subniche", label: "Sous-niche", group: "Classer", icon: "◌" },
  { kind: "audience", label: "Audience", group: "Classer", icon: "♧" },
  { kind: "tag", label: "Tag", group: "Classer", icon: "⌑" },
  { kind: "source", label: "Source", group: "Produire", icon: "▤" },
  { kind: "image", label: "Image", group: "Produire", icon: "▧" },
  { kind: "video", label: "Vidéo", group: "Produire", icon: "▶" },
  { kind: "prompt", label: "Prompt", group: "Produire", icon: "</>" },
  { kind: "scene", label: "Scène", group: "Produire", icon: "▥" },
  { kind: "sound", label: "Son", group: "Produire", icon: "◖" },
  { kind: "publication", label: "Publication", group: "Produire", icon: "↗" },
];

const PAGE_NAMES = ["Carte maître", "Recherche", "Variantes", "Production"];

const initialNodes: AtlasNode[] = [
  {
    id: "question",
    kind: "question",
    title: "QUESTION",
    body: "Comment rendre la transformation irrésistible ?",
    x: 55,
    y: 68,
    w: 220,
    h: 112,
  },
  {
    id: "niche",
    kind: "niche",
    title: "NICHE",
    body: "Rénovation et restauration",
    x: 520,
    y: 52,
    w: 240,
    h: 112,
  },
  {
    id: "subniche",
    kind: "subniche",
    title: "SOUS-NICHE",
    body: "Maisons oubliées",
    x: 805,
    y: 84,
    w: 220,
    h: 88,
  },
  {
    id: "source",
    kind: "source",
    title: "SOURCE VIDÉO",
    body: "Interview artisan restaurateur",
    x: 0,
    y: 262,
    w: 290,
    h: 120,
    src: asset01.src,
    meta: "MP4 · 01:24",
  },
  {
    id: "idea",
    kind: "idea",
    title: "IDÉE CENTRALE",
    body: "La maison oubliée reprend vie",
    x: 390,
    y: 240,
    w: 310,
    h: 126,
    status: "prêt",
  },
  {
    id: "observation",
    kind: "observation",
    title: "OBSERVATION",
    body: "Le reveal maintient la curiosité",
    x: 790,
    y: 270,
    w: 240,
    h: 106,
  },
  {
    id: "variants",
    kind: "variants",
    title: "VARIANTES",
    body: "Trois angles à comparer",
    x: 55,
    y: 455,
    w: 335,
    h: 292,
    status: "en comparaison",
  },
  {
    id: "hypothesis",
    kind: "hypothesis",
    title: "HYPOTHÈSE",
    body: "Les avant/après + story émotionnelle = rétention maximale",
    x: 450,
    y: 460,
    w: 250,
    h: 114,
  },
  {
    id: "prompt-04",
    kind: "prompt",
    title: "PROMPT VIDÉO",
    body: "Scène 04",
    x: 825,
    y: 432,
    w: 280,
    h: 170,
    status: "prêt",
    meta: "16:9 · 7 s",
    prompt: asset04.prompt,
  },
  {
    id: "images",
    kind: "image",
    title: "IMAGES · 9 plans / 5 s",
    body: "Planche originale",
    x: 510,
    y: 668,
    w: 230,
    h: 202,
    status: "à vérifier",
    src: asset04.src,
    prompt: asset04.prompt,
    meta: "9 images · V2",
  },
  {
    id: "clip",
    kind: "clip",
    title: "CLIP VIDÉO · 00:05",
    body: "Image → mouvement",
    x: 790,
    y: 668,
    w: 245,
    h: 202,
    status: "à vérifier",
    src: "/production/renovation/12_revelation_finale.webp",
    prompt: asset04.prompt,
    meta: "00:00 — 00:05",
  },
  {
    id: "montage",
    kind: "montage",
    title: "MONTAGE CAPCUT",
    body: "Séquence finale",
    x: 1085,
    y: 668,
    w: 240,
    h: 202,
    status: "en cours",
    src: "/production/renovation/12_revelation_finale.webp",
    meta: "9:16 · piste 01",
  },
];

const initialLinks: AtlasLink[] = [
  { id: "question-idea", from: "question", to: "idea", type: "Inspire" },
  { id: "niche-idea", from: "niche", to: "idea", type: "Référence" },
  { id: "niche-subniche", from: "niche", to: "subniche", type: "Flux" },
  { id: "source-idea", from: "source", to: "idea", type: "Référence" },
  { id: "idea-observation", from: "idea", to: "observation", type: "Inspire" },
  { id: "idea-variants", from: "idea", to: "variants", type: "Inspire" },
  { id: "idea-hypothesis", from: "idea", to: "hypothesis", type: "Flux" },
  { id: "idea-prompt", from: "idea", to: "prompt-04", type: "Produit" },
  { id: "prompt-images", from: "prompt-04", to: "images", type: "Produit" },
  { id: "images-clip", from: "images", to: "clip", type: "Flux" },
  { id: "clip-montage", from: "clip", to: "montage", type: "Flux" },
];

const initialHistory: HistoryEntry[] = [
  { time: "Aujourd’hui · 10:32", text: "Image · Plan 04 sélectionnée" },
  { time: "Aujourd’hui · 10:24", text: "Variante B reliée au prompt Scène 04" },
  { time: "Hier · 18:12", text: "Nouveau projet créé depuis une idée" },
];

let atlasIdCounter = 0;

function createAtlasId(prefix: string) {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `${prefix}-${crypto.randomUUID()}`;
  }
  atlasIdCounter += 1;
  return `${prefix}-${atlasIdCounter}`;
}

function iconFor(kind: AtlasKind) {
  return NODE_LIBRARY.find((item) => item.kind === kind)?.icon ?? (kind === "idea" ? "✦" : "□");
}

function kindLabel(kind: AtlasKind) {
  if (kind === "clip") return "Vidéo";
  if (kind === "montage") return "Montage";
  if (kind === "variants") return "Variantes";
  return NODE_LIBRARY.find((item) => item.kind === kind)?.label ?? "Bloc";
}

function kindColor(kind: AtlasKind) {
  if (["idea", "niche", "subniche", "variants"].includes(kind)) return "violet";
  if (["source", "prompt", "image"].includes(kind)) return "blue";
  if (["clip", "video", "hypothesis"].includes(kind)) return "coral";
  if (["observation", "question"].includes(kind)) return "orange";
  if (["montage", "publication"].includes(kind)) return "ink";
  return "green";
}

function defaultCopy(kind: AtlasKind) {
  const item = NODE_LIBRARY.find((entry) => entry.kind === kind);
  return {
    title: (item?.label ?? "Nouveau bloc").toUpperCase(),
    body:
      kind === "question"
        ? "Quelle question doit guider cette exploration ?"
        : kind === "thought"
          ? "Écrire une pensée à conserver…"
          : kind === "prompt"
            ? "Décrire précisément la scène, le mouvement et les contraintes…"
            : kind === "source"
              ? "Ajouter une source à examiner…"
              : "Ajouter une information utile au projet…",
  };
}

export default function ContentAtlasV4() {
  const stageRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<{ id: string; pointerId: number; startX: number; startY: number; nodeX: number; nodeY: number } | null>(null);
  const panRef = useRef<{ pointerId: number; startX: number; startY: number; panX: number; panY: number } | null>(null);
  const toastTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [nodes, setNodes] = useState<AtlasNode[]>(initialNodes);
  const [links, setLinks] = useState<AtlasLink[]>(initialLinks);
  const [activeTool, setActiveTool] = useState<Tool>("select");
  const [leftTab, setLeftTab] = useState<LeftTab>("layers");
  const [activePage, setActivePage] = useState("Carte maître");
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("details");
  const [selectedNodeId, setSelectedNodeId] = useState("images");
  const [selectedLinkId, setSelectedLinkId] = useState("");
  const [pendingLinkFrom, setPendingLinkFrom] = useState("");
  const [pendingLinkTo, setPendingLinkTo] = useState("");
  const [pendingLinkType, setPendingLinkType] = useState<LinkType>("Produit");
  const [zoom, setZoom] = useState(.72);
  const [pan, setPan] = useState({ x: 32, y: 14 });
  const [query, setQuery] = useState("");
  const [toast, setToast] = useState("");
  const [history, setHistory] = useState<HistoryEntry[]>(initialHistory);
  const [clipChecks, setClipChecks] = useState([true, true, false, false]);
  const [selectedVariant, setSelectedVariant] = useState("B");

  const nodeMap = useMemo(() => new Map(nodes.map((node) => [node.id, node])), [nodes]);
  const selectedNode = selectedNodeId ? nodeMap.get(selectedNodeId) ?? null : null;
  const selectedLink = selectedLinkId ? links.find((link) => link.id === selectedLinkId) ?? null : null;
  const pendingFromNode = pendingLinkFrom ? nodeMap.get(pendingLinkFrom) ?? null : null;
  const pendingToNode = pendingLinkTo ? nodeMap.get(pendingLinkTo) ?? null : null;
  const relatedLinks = selectedNode
    ? links.filter((link) => link.from === selectedNode.id || link.to === selectedNode.id)
    : [];
  const filteredLibrary = NODE_LIBRARY.filter((item) => item.label.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
  const showVariantCompare = selectedNodeId === "variants" || activePage === "Variantes";

  function notify(message: string) {
    setToast(message);
    if (toastTimer.current) clearTimeout(toastTimer.current);
    toastTimer.current = setTimeout(() => setToast(""), 2200);
  }

  function addHistory(text: string) {
    setHistory((current) => [{ time: "À l’instant", text }, ...current].slice(0, 8));
  }

  function updateNode(id: string, patch: Partial<AtlasNode>) {
    setNodes((current) => current.map((node) => (node.id === id ? { ...node, ...patch } : node)));
  }

  function activateTool(tool: Tool) {
    if (tool !== "link") {
      setPendingLinkFrom("");
      setPendingLinkTo("");
    }
    setSelectedLinkId("");
    setActiveTool(tool);
  }

  function canvasPoint(event: ReactPointerEvent<HTMLDivElement>) {
    const rect = stageRef.current?.getBoundingClientRect();
    if (!rect) return { x: 500, y: 300 };
    return {
      x: (event.clientX - rect.left - pan.x) / zoom,
      y: (event.clientY - rect.top - pan.y) / zoom,
    };
  }

  function addNodeAt(kind: AtlasKind, x: number, y: number) {
    const copy = defaultCopy(kind);
    const id = createAtlasId(kind);
    const newNode: AtlasNode = {
      id,
      kind,
      title: copy.title,
      body: copy.body,
      x: Math.max(12, x - 100),
      y: Math.max(12, y - 52),
      w: kind === "thought" || kind === "question" ? 230 : 250,
      h: kind === "thought" ? 102 : 118,
      status: "à vérifier",
    };
    setNodes((current) => [...current, newNode]);
    setSelectedNodeId(id);
    setActivePage("Carte maître");
    addHistory(`${kindLabel(kind)} ajouté au canvas`);
    notify(`${kindLabel(kind)} ajouté au canvas.`);
  }

  function handleLibraryAdd(kind: AtlasKind) {
    addNodeAt(kind, 540 + (nodes.length % 3) * 38, 360 + (nodes.length % 4) * 42);
  }

  function handleStagePointerDown(event: ReactPointerEvent<HTMLDivElement>) {
    if (event.target !== event.currentTarget) return;
    if (activeTool === "text") {
      const point = canvasPoint(event);
      addNodeAt("thought", point.x, point.y);
      return;
    }
    if (activeTool === "card") {
      const point = canvasPoint(event);
      addNodeAt("question", point.x, point.y);
      return;
    }
    if (activeTool === "media") {
      const point = canvasPoint(event);
      addNodeAt("image", point.x, point.y);
      return;
    }
    if (activeTool === "comment") {
      const point = canvasPoint(event);
      addNodeAt("comment", point.x, point.y);
      return;
    }
    if (activeTool === "hand" || event.button === 1) {
      panRef.current = {
        pointerId: event.pointerId,
        startX: event.clientX,
        startY: event.clientY,
        panX: pan.x,
        panY: pan.y,
      };
      event.currentTarget.setPointerCapture(event.pointerId);
      return;
    }
    setSelectedNodeId("");
    setSelectedLinkId("");
  }

  function handleStagePointerMove(event: ReactPointerEvent<HTMLDivElement>) {
    const panState = panRef.current;
    if (!panState || panState.pointerId !== event.pointerId) return;
    setPan({
      x: panState.panX + event.clientX - panState.startX,
      y: panState.panY + event.clientY - panState.startY,
    });
  }

  function handleStagePointerUp(event: ReactPointerEvent<HTMLDivElement>) {
    if (panRef.current?.pointerId === event.pointerId) panRef.current = null;
  }

  function handleNodePointerDown(node: AtlasNode, event: ReactPointerEvent<HTMLElement>) {
    event.stopPropagation();
    if (event.button !== 0) return;
    if (activeTool === "link") {
      if (!pendingLinkFrom) {
        setPendingLinkFrom(node.id);
        setSelectedNodeId(node.id);
        notify("Choisis le bloc d’arrivée pour terminer la relation.");
      } else if (pendingLinkFrom !== node.id) {
        setPendingLinkTo(node.id);
        setSelectedNodeId(node.id);
        setInspectorTab("details");
        notify("Relation en attente : choisis son type dans l’inspecteur.");
      }
      return;
    }
    setSelectedNodeId(node.id);
    setSelectedLinkId("");
    setActivePage(node.kind === "variants" ? "Variantes" : node.kind === "clip" || node.kind === "montage" || node.kind === "image" ? "Production" : "Carte maître");
    if (activeTool !== "select") return;
    dragRef.current = {
      id: node.id,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      nodeX: node.x,
      nodeY: node.y,
    };
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function handleNodePointerMove(event: ReactPointerEvent<HTMLElement>) {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    updateNode(drag.id, {
      x: Math.max(0, drag.nodeX + (event.clientX - drag.startX) / zoom),
      y: Math.max(0, drag.nodeY + (event.clientY - drag.startY) / zoom),
    });
  }

  function handleNodePointerUp(event: ReactPointerEvent<HTMLElement>) {
    if (dragRef.current?.pointerId === event.pointerId) {
      dragRef.current = null;
      addHistory("Position d’un bloc mise à jour");
    }
  }

  function createPendingLink() {
    if (!pendingFromNode || !pendingToNode) return;
    const exists = links.some((link) => link.from === pendingFromNode.id && link.to === pendingToNode.id);
    if (exists) {
      notify("Cette relation existe déjà.");
      return;
    }
    const newLink: AtlasLink = {
      id: createAtlasId(`${pendingFromNode.id}-${pendingToNode.id}`),
      from: pendingFromNode.id,
      to: pendingToNode.id,
      type: pendingLinkType,
    };
    setLinks((current) => [...current, newLink]);
    setSelectedLinkId(newLink.id);
    setPendingLinkFrom("");
    setPendingLinkTo("");
    setActiveTool("select");
    addHistory(`Lien ${pendingLinkType.toLocaleLowerCase()} créé`);
    notify("Lien créé sur le canvas.");
  }

  function cancelPendingLink() {
    setPendingLinkFrom("");
    setPendingLinkTo("");
    setActiveTool("select");
    notify("Création du lien annulée.");
  }

  function selectPage(page: string) {
    setActivePage(page);
    setSelectedLinkId("");
    if (page === "Variantes") setSelectedNodeId("variants");
    if (page === "Production") setSelectedNodeId("clip");
    if (page === "Recherche") setSelectedNodeId("source");
    if (page === "Carte maître") setSelectedNodeId("idea");
  }

  function changeZoom(next: number) {
    setZoom(Math.min(1.2, Math.max(.42, Number(next.toFixed(2)))));
  }

  function resetCanvas() {
    setZoom(.72);
    setPan({ x: 32, y: 14 });
    notify("Vue d’ensemble restaurée.");
  }

  function resetLinks() {
    if (!window.confirm("Réinitialiser toutes les relations du modèle ? Les liens ajoutés ou retirés sur ce canvas seront remplacés par les relations initiales.")) return;
    setLinks(initialLinks);
    setSelectedLinkId("");
    addHistory("Relations du modèle restaurées");
    notify("Relations restaurées.");
  }

  function deleteSelectedLink() {
    if (!selectedLink) return;
    if (!window.confirm("Supprimer ce lien du canvas ? Cette action ne supprime aucun bloc ni fichier.")) return;
    setLinks((current) => current.filter((link) => link.id !== selectedLink.id));
    setSelectedLinkId("");
    addHistory("Lien supprimé du canvas");
    notify("Lien supprimé du canvas.");
  }

  async function copyPrompt() {
    if (!selectedNode) return;
    const prompt = selectedNode.prompt || asset04.prompt;
    try {
      await navigator.clipboard.writeText(prompt);
      addHistory(`Prompt copié · ${selectedNode.title}`);
      notify("Prompt copié.");
    } catch {
      notify("La copie automatique n’est pas disponible.");
    }
  }

  function downloadAsset() {
    if (!selectedNode?.src) return;
    const anchor = document.createElement("a");
    anchor.href = selectedNode.src;
    anchor.download = selectedNode.src.split("/").pop() || "asset-content-atlas";
    anchor.click();
    addHistory(`Téléchargement demandé · ${selectedNode.title}`);
    notify("Téléchargement de l’asset demandé.");
  }

  function validateClip() {
    updateNode("clip", { status: "validée" });
    setClipChecks([true, true, true, true]);
    addHistory("Clip vidéo validé pour le montage");
    notify("Clip validé. Il peut passer dans le montage.");
  }

  function markClipForReview() {
    updateNode("clip", { status: "à vérifier" });
    addHistory("Clip marqué pour une nouvelle vérification");
    notify("Clip marqué à revoir.");
  }

  function chooseVariant(letter: string) {
    setSelectedVariant(letter);
    updateNode("variants", { status: "prêt" });
    addHistory(`Variante ${letter} choisie pour la production`);
    notify(`Variante ${letter} choisie.`);
  }

  function duplicateVariant() {
    const id = createAtlasId("variant-copy");
    const node: AtlasNode = {
      id,
      kind: "thought",
      title: "VARIANTE B · COPIE",
      body: "Nouvel angle à préciser avant production.",
      x: 90,
      y: 780,
      w: 250,
      h: 104,
      status: "à vérifier",
      src: "/production/renovation/04_pose_encadrement_fenetre.webp",
    };
    setNodes((current) => [...current, node]);
    setSelectedNodeId(id);
    addHistory("Copie de la Variante B créée");
    notify("Nouvelle variante créée.");
  }

  function renderLinkPath(link: AtlasLink) {
    const from = nodeMap.get(link.from);
    const to = nodeMap.get(link.to);
    if (!from || !to) return "";
    const startX = from.x + from.w;
    const startY = from.y + from.h / 2;
    const endX = to.x;
    const endY = to.y + to.h / 2;
    const bend = Math.max(58, Math.abs(endX - startX) * .42);
    return `M ${startX} ${startY} C ${startX + bend} ${startY}, ${endX - bend} ${endY}, ${endX} ${endY}`;
  }

  function renderNode(node: AtlasNode) {
    const selected = selectedNodeId === node.id;
    const nodeClass = `atlas-v4-node atlas-v4-node-${kindColor(node.kind)} atlas-v4-node-${node.kind} ${selected ? "is-selected" : ""} ${node.status === "validée" ? "is-validated" : ""}`;
    if (node.kind === "variants") {
      return (
        <article
          key={node.id}
          className={nodeClass}
          style={{ left: node.x, top: node.y, width: node.w, height: node.h }}
          onPointerDown={(event) => handleNodePointerDown(node, event)}
          onPointerMove={handleNodePointerMove}
          onPointerUp={handleNodePointerUp}
          aria-label="Groupe de variantes"
        >
          <div className="atlas-v4-node-kicker"><span>{iconFor(node.kind)}</span>{node.title}<b>{node.status}</b></div>
          <div className="atlas-v4-variant-row"><span className="atlas-v4-variant-letter">A</span><span><strong>VARIANTE A</strong><small>Focus sur l’émotion de découverte</small></span><Image src="/production/renovation/12_revelation_finale.webp" width={72} height={48} alt="" /></div>
          <div className={`atlas-v4-variant-row ${selectedVariant === "B" ? "is-recommended" : ""}`}><span className="atlas-v4-variant-letter">B</span><span><strong>VARIANTE B</strong><small>Focus sur la transformation visuelle</small></span><Image src="/production/renovation/09_interieur_parquet.webp" width={72} height={48} alt="" /></div>
          <div className="atlas-v4-variant-row"><span className="atlas-v4-variant-letter">C</span><span><strong>VARIANTE C</strong><small>Focus sur l’artisan et le savoir-faire</small></span><Image src="/production/renovation/11_terrasse_jardin.webp" width={72} height={48} alt="" /></div>
        </article>
      );
    }
    const isMedia = ["source", "image", "clip", "montage"].includes(node.kind);
    return (
      <article
        key={node.id}
        className={nodeClass}
        style={{ left: node.x, top: node.y, width: node.w, height: node.h }}
        onPointerDown={(event) => handleNodePointerDown(node, event)}
        onPointerMove={handleNodePointerMove}
        onPointerUp={handleNodePointerUp}
        aria-label={`${kindLabel(node.kind)} ${node.title}`}
      >
        <div className="atlas-v4-node-kicker"><span>{iconFor(node.kind)}</span>{node.title}{node.status ? <b className={node.status === "validée" ? "done" : ""}>{node.status}</b> : null}</div>
        {isMedia && node.src ? <Image className="atlas-v4-node-image" src={node.src} width={400} height={220} unoptimized alt="" /> : null}
        <div className="atlas-v4-node-body">{node.body}</div>
        {node.kind === "prompt" ? <div className="atlas-v4-prompt-lines"><i /><i /><i /></div> : null}
        {node.kind === "image" ? <div className="atlas-v4-contact-sheet">{["01_deblaiement_brouette.webp", "04_pose_encadrement_fenetre.webp", "08_facade_chaux.webp", "09_interieur_parquet.webp", "11_terrasse_jardin.webp", "12_revelation_finale.webp"].map((src) => <Image key={src} src={`/production/renovation/${src}`} width={96} height={54} alt="" />)}</div> : null}
        {node.kind === "clip" ? <div className="atlas-v4-node-play">▶</div> : null}
        {node.kind === "montage" ? <div className="atlas-v4-mini-timeline"><i /><i /><i /></div> : null}
        {node.meta ? <small className="atlas-v4-node-meta">{node.meta}</small> : null}
      </article>
    );
  }

  const renderInspector = () => {
    if ((pendingFromNode && pendingToNode) || selectedLink) {
      const from = selectedLink ? nodeMap.get(selectedLink.from) : pendingFromNode;
      const to = selectedLink ? nodeMap.get(selectedLink.to) : pendingToNode;
      const relationType = selectedLink?.type ?? pendingLinkType;
      return (
        <InspectorFrame tabs={inspectorTab} onTab={setInspectorTab}>
          {inspectorTab === "details" ? <>
            <div className="atlas-v4-inspector-title"><span className="atlas-v4-inspector-icon">↗</span><div><span>RELATION</span><h2>{selectedLink ? "Lien sélectionné" : "Lien en cours"}</h2></div></div>
            <div className="atlas-v4-field"><span className="atlas-v4-field-label">DEPUIS</span><div className="atlas-v4-relation-pill">{from?.title ?? "Bloc source"}</div></div>
            <div className="atlas-v4-field"><span className="atlas-v4-field-label">VERS</span><div className="atlas-v4-relation-pill">{to?.title ?? "Bloc cible"}</div></div>
            <div className="atlas-v4-field"><label htmlFor="atlas-v4-relation-type">TYPE DE LIEN</label><select id="atlas-v4-relation-type" value={relationType} onChange={(event) => setPendingLinkType(event.target.value as LinkType)} disabled={Boolean(selectedLink)}><option>Inspire</option><option>Produit</option><option>Référence</option><option>Flux</option></select></div>
            <p className="atlas-v4-inspector-hint">{relationType === "Produit" ? "Relie une intention à un élément de production." : relationType === "Référence" ? "Conserve la provenance ou le contexte d’un bloc." : "Décris comment un bloc influence l’autre."}</p>
            {selectedLink ? <button className="atlas-v4-button atlas-v4-button-danger" type="button" onClick={deleteSelectedLink}>Supprimer le lien</button> : <div className="atlas-v4-action-stack"><button className="atlas-v4-button atlas-v4-button-primary" type="button" onClick={createPendingLink}>Créer le lien</button><button className="atlas-v4-button" type="button" onClick={cancelPendingLink}>Annuler</button></div>}
          </> : inspectorTab === "links" ? <LinkList links={selectedLink ? [selectedLink] : []} nodeMap={nodeMap} /> : <HistoryList history={history} />}
        </InspectorFrame>
      );
    }
    if (!selectedNode) {
      return <InspectorFrame tabs={inspectorTab} onTab={setInspectorTab}><EmptyInspector onAdd={() => activateTool("card")} /></InspectorFrame>;
    }
    if (showVariantCompare && selectedNode.kind === "variants") {
      return (
        <InspectorFrame tabs={inspectorTab} onTab={setInspectorTab}>
          {inspectorTab === "details" ? <VariantInspector selectedVariant={selectedVariant} onChoose={chooseVariant} onDuplicate={duplicateVariant} /> : inspectorTab === "links" ? <LinkList links={relatedLinks} nodeMap={nodeMap} /> : <HistoryList history={history} />}
        </InspectorFrame>
      );
    }
    return (
      <InspectorFrame tabs={inspectorTab} onTab={setInspectorTab}>
        {inspectorTab === "details" ? <NodeInspector node={selectedNode} clipChecks={clipChecks} onToggleCheck={(index) => setClipChecks((current) => current.map((value, i) => i === index ? !value : value))} onUpdate={updateNode} onCopy={copyPrompt} onDownload={downloadAsset} onValidate={validateClip} onReview={markClipForReview} /> : inspectorTab === "links" ? <LinkList links={relatedLinks} nodeMap={nodeMap} /> : <HistoryList history={history} />}
      </InspectorFrame>
    );
  };

  return (
    <main className="atlas-v4-shell">
      <header className="atlas-v4-topbar">
        <a className="atlas-v4-brand" href="/v4" aria-label="Content Atlas V4, accueil">
          <span className="atlas-v4-brand-mark">◇</span><span><strong>CONTENT ATLAS · V4</strong><small>CANVAS MULTIMÉDIA</small></span>
        </a>
        <button className="atlas-v4-project-select" type="button" onClick={() => notify("Projet local actif.")}>La maison oubliée reprend vie <span>⌄</span></button>
        <nav className="atlas-v4-toolbar" aria-label="Outils du canvas">
          <ToolButton tool="select" active={activeTool} onClick={activateTool} label="Sélectionner" icon="⌁" />
          <ToolButton tool="hand" active={activeTool} onClick={activateTool} label="Déplacer le canvas" icon="✋" />
          <ToolButton tool="link" active={activeTool} onClick={activateTool} label="Créer un lien" icon="↗" />
          <ToolButton tool="text" active={activeTool} onClick={activateTool} label="Ajouter une pensée" icon="T" />
          <ToolButton tool="card" active={activeTool} onClick={activateTool} label="Ajouter un bloc" icon="▤" />
          <ToolButton tool="media" active={activeTool} onClick={activateTool} label="Ajouter un média" icon="▧" />
          <ToolButton tool="comment" active={activeTool} onClick={activateTool} label="Ajouter un commentaire" icon="◌" />
          <span className="atlas-v4-toolbar-separator" />
          <button className="atlas-v4-toolbar-icon" type="button" aria-label="Réinitialiser les liens" title="Réinitialiser les liens du modèle" onClick={resetLinks}>↶</button>
          <button className="atlas-v4-toolbar-icon muted" type="button" aria-label="Rétablir" title="Rétablir la dernière action (indisponible)" onClick={() => notify("Rétablissement non disponible dans ce prototype.")}>↷</button>
        </nav>
        <div className="atlas-v4-top-actions"><div className="atlas-v4-search"><span>⌕</span><input aria-label="Rechercher dans le canvas" placeholder="Rechercher" /><kbd>⌘ K</kbd></div><button className="atlas-v4-help" type="button" onClick={() => notify("Astuce : utilise la main pour déplacer le canvas.")}>?</button><button className="atlas-v4-share" type="button" onClick={() => notify("Le projet reste local et privé.")}>⌁ Partager</button></div>
      </header>

      <div className="atlas-v4-workspace">
        <aside className="atlas-v4-left-sidebar">
          <div className="atlas-v4-sidebar-tabs"><button type="button" className={leftTab === "layers" ? "active" : ""} onClick={() => setLeftTab("layers")}>CALQUES</button><button type="button" className={leftTab === "library" ? "active" : ""} onClick={() => setLeftTab("library")}>BIBLIOTHÈQUE</button></div>
          {leftTab === "layers" ? <>
            <div className="atlas-v4-sidebar-section"><div className="atlas-v4-sidebar-heading"><span>Pages</span><button type="button" onClick={() => notify("Nouvelle page locale à venir.")}>＋</button></div>{PAGE_NAMES.map((page) => <button key={page} className={`atlas-v4-page-row ${activePage === page ? "active" : ""}`} type="button" onClick={() => selectPage(page)}><span>{page === "Carte maître" ? "⌂" : page === "Recherche" ? "◈" : page === "Variantes" ? "◇" : "▥"}</span>{page}</button>)}</div>
            <div className="atlas-v4-sidebar-section atlas-v4-layer-list"><div className="atlas-v4-sidebar-heading"><span>Objets sur la page</span><small>{nodes.length}</small></div>{nodes.slice(0, 13).map((node) => <button key={node.id} type="button" className={selectedNodeId === node.id ? "active" : ""} onClick={() => setSelectedNodeId(node.id)}><span className={`atlas-v4-layer-icon ${kindColor(node.kind)}`}>{iconFor(node.kind)}</span><span>{node.title}</span><i>{node.status === "validée" ? "✓" : ""}</i></button>)}</div>
          </> : <>
            <div className="atlas-v4-library-search"><span>⌕</span><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Filtrer les blocs" aria-label="Filtrer les blocs" /></div>
            {["Réfléchir", "Classer", "Produire"].map((group) => <div className="atlas-v4-sidebar-section atlas-v4-library-group" key={group}><div className="atlas-v4-sidebar-heading"><span>{group.toUpperCase()}</span><span>⌄</span></div>{filteredLibrary.filter((item) => item.group === group).map((item) => <button key={item.kind} type="button" onClick={() => handleLibraryAdd(item.kind)}><span className={`atlas-v4-layer-icon ${kindColor(item.kind)}`}>{item.icon}</span><span>{item.label}</span><i>＋</i></button>)}</div>)}
          </>}
          <div className="atlas-v4-sidebar-spacer" /><div className="atlas-v4-local-badge"><span />Médias locaux · projet actif<br /><small>Médias traités localement</small></div>
        </aside>

        <section className={`atlas-v4-stage atlas-v4-tool-${activeTool}`} ref={stageRef} onPointerDown={handleStagePointerDown} onPointerMove={handleStagePointerMove} onPointerUp={handleStagePointerUp} onPointerCancel={handleStagePointerUp} aria-label="Canvas Content Atlas V4">
          <div className="atlas-v4-stage-hint"><span className="atlas-v4-hint-dot" /> Canvas libre · {nodes.length} blocs · {links.length} liens <span>Glisser pour déplacer · molette pour zoomer</span></div>
          <div className="atlas-v4-world" style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }}>
            <div className="atlas-v4-production-frame" aria-label="Chaîne de production"><span>CHAÎNE DE PRODUCTION</span></div>
            <svg className="atlas-v4-link-layer" width="1600" height="940" viewBox="0 0 1600 940" aria-label="Relations entre les blocs">
              <defs><marker id="atlas-v4-arrow-violet" markerWidth="9" markerHeight="9" refX="7" refY="4" orient="auto"><path d="M0,0 L8,4 L0,8" fill="none" stroke="#7355dc" strokeWidth="1.5" /></marker><marker id="atlas-v4-arrow-blue" markerWidth="9" markerHeight="9" refX="7" refY="4" orient="auto"><path d="M0,0 L8,4 L0,8" fill="none" stroke="#4389e7" strokeWidth="1.5" /></marker><marker id="atlas-v4-arrow-orange" markerWidth="9" markerHeight="9" refX="7" refY="4" orient="auto"><path d="M0,0 L8,4 L0,8" fill="none" stroke="#f09b43" strokeWidth="1.5" /></marker><marker id="atlas-v4-arrow-green" markerWidth="9" markerHeight="9" refX="7" refY="4" orient="auto"><path d="M0,0 L8,4 L0,8" fill="none" stroke="#59a978" strokeWidth="1.5" /></marker></defs>
              {links.map((link) => <path key={link.id} className={`atlas-v4-connection atlas-v4-connection-${link.type.toLocaleLowerCase()} ${selectedLinkId === link.id ? "is-selected" : ""}`} d={renderLinkPath(link)} markerEnd={`url(#atlas-v4-arrow-${link.type === "Référence" || link.type === "Produit" ? "blue" : link.type === "Inspire" ? "orange" : "violet"})`} onClick={(event) => { event.stopPropagation(); setSelectedLinkId(link.id); setSelectedNodeId(""); setInspectorTab("details"); }} tabIndex={0} role="button" aria-label={`Lien ${link.from} vers ${link.to}`} />)}
              {pendingFromNode && pendingToNode ? <path className="atlas-v4-pending-connection" d={renderLinkPath({ id: "pending", from: pendingFromNode.id, to: pendingToNode.id, type: pendingLinkType })} markerEnd="url(#atlas-v4-arrow-violet)" /> : null}
            </svg>
            {nodes.map(renderNode)}
            {showVariantCompare ? <VariantComparePanel selected={selectedVariant} onChoose={chooseVariant} onClose={() => selectPage("Carte maître")} /> : null}
            {pendingLinkFrom && pendingLinkTo ? <LinkPopover type={pendingLinkType} onType={setPendingLinkType} onCreate={createPendingLink} onCancel={cancelPendingLink} /> : null}
          </div>
          <div className="atlas-v4-minimap"><span className="atlas-v4-mini-node violet" /><span className="atlas-v4-mini-node blue" /><span className="atlas-v4-mini-node orange" /><span className="atlas-v4-mini-node green" /><span className="atlas-v4-mini-node ink" /><i /></div>
          <div className="atlas-v4-canvas-controls"><button type="button" onClick={() => changeZoom(zoom - .08)} aria-label="Réduire le zoom">−</button><strong>{Math.round(zoom * 100)}%</strong><button type="button" onClick={() => changeZoom(zoom + .08)} aria-label="Augmenter le zoom">＋</button><span /><button type="button" onClick={resetCanvas} aria-label="Vue d’ensemble">⌗</button><button type="button" onClick={() => notify("Raccourci : espace + glisser pour naviguer.")} aria-label="Aide">?</button></div>
          {toast ? <div className="atlas-v4-toast" role="status">{toast}</div> : null}
        </section>

        <aside className="atlas-v4-right-inspector">{renderInspector()}</aside>
      </div>
    </main>
  );
}

function ToolButton({ tool, active, onClick, label, icon }: { tool: Tool; active: Tool; onClick: (tool: Tool) => void; label: string; icon: string }) {
  return <button className={`atlas-v4-tool-button ${active === tool ? "active" : ""}`} type="button" aria-label={label} aria-pressed={active === tool} onClick={() => onClick(tool)}><span>{icon}</span></button>;
}

function InspectorFrame({ tabs, onTab, children }: { tabs: InspectorTab; onTab: (tab: InspectorTab) => void; children: ReactNode }) {
  return <div className="atlas-v4-inspector-frame"><div className="atlas-v4-inspector-tabs"><button type="button" className={tabs === "details" ? "active" : ""} onClick={() => onTab("details")}>DÉTAILS</button><button type="button" className={tabs === "links" ? "active" : ""} onClick={() => onTab("links")}>LIENS</button><button type="button" className={tabs === "history" ? "active" : ""} onClick={() => onTab("history")}>HISTORIQUE</button></div><div className="atlas-v4-inspector-scroll">{children}</div></div>;
}

function NodeInspector({ node, clipChecks, onToggleCheck, onUpdate, onCopy, onDownload, onValidate, onReview }: { node: AtlasNode; clipChecks: boolean[]; onToggleCheck: (index: number) => void; onUpdate: (id: string, patch: Partial<AtlasNode>) => void; onCopy: () => void; onDownload: () => void; onValidate: () => void; onReview: () => void }) {
  const isClip = node.kind === "clip";
  const isImage = node.kind === "image";
  const prompt = node.prompt || asset04.prompt;
  return <>
    <div className="atlas-v4-inspector-title"><span className={`atlas-v4-inspector-icon ${kindColor(node.kind)}`}>{iconFor(node.kind)}</span><div><span>{kindLabel(node.kind).toUpperCase()}</span><h2>{node.title}</h2></div></div>
    {node.src && (isImage || isClip || node.kind === "montage") ? <div className="atlas-v4-inspector-preview"><Image src={node.src} width={520} height={292} unoptimized alt="Aperçu de l’asset sélectionné" />{isClip ? <span>▶</span> : null}</div> : null}
    {isClip ? <div className="atlas-v4-video-controls"><span>◀</span><b>▶</b><span>▶|</span><i /><small>00:00</small><strong>00:03</strong><small>00:05</small></div> : null}
    <div className="atlas-v4-field"><label htmlFor={`atlas-v4-title-${node.id}`}>TITRE</label><input id={`atlas-v4-title-${node.id}`} value={node.title} onChange={(event) => onUpdate(node.id, { title: event.target.value })} /></div>
    {isClip ? <><div className="atlas-v4-field"><label htmlFor={`atlas-v4-status-${node.id}`}>STATUT</label><select id={`atlas-v4-status-${node.id}`} value={node.status} onChange={(event) => onUpdate(node.id, { status: event.target.value as AtlasNode["status"] })}><option>à vérifier</option><option>validée</option><option>en cours</option></select></div><div className="atlas-v4-detail-grid"><div><span className="atlas-v4-field-label">DURÉE</span><strong>00:05</strong></div><div><span className="atlas-v4-field-label">SOURCE</span><strong>Images · Plan 04</strong></div><div><span className="atlas-v4-field-label">VARIANTE</span><strong>B</strong></div></div></> : null}
    {!isClip ? <div className="atlas-v4-field"><label htmlFor={`atlas-v4-body-${node.id}`}>CONTENU</label><textarea id={`atlas-v4-body-${node.id}`} value={node.body} onChange={(event) => onUpdate(node.id, { body: event.target.value })} /></div> : null}
    {isClip ? <div className="atlas-v4-checklist"><div className="atlas-v4-section-title">CONTRÔLE RAPIDE <small>4 points</small></div>{["Continuité du décor", "Mouvement naturel", "Visages et mains", "Aucun texte ni logo"].map((label, index) => <button key={label} type="button" className={clipChecks[index] ? "checked" : ""} onClick={() => onToggleCheck(index)}><span>{clipChecks[index] ? "✓" : "○"}</span>{label}</button>)}</div> : null}
    {!isClip && <div className="atlas-v4-field"><label htmlFor={`atlas-v4-prompt-${node.id}`}>PROMPT ASSOCIÉ</label><textarea id={`atlas-v4-prompt-${node.id}`} className="atlas-v4-prompt-area" value={prompt} onChange={(event) => onUpdate(node.id, { prompt: event.target.value })} /></div>}
    {isClip ? <div className="atlas-v4-action-stack"><button className="atlas-v4-button atlas-v4-button-primary" type="button" onClick={onValidate}>✓ Valider le clip</button><button className="atlas-v4-button" type="button" onClick={onReview}>◌ Marquer à revoir</button><div className="atlas-v4-inline-actions"><button type="button" onClick={onCopy}>▣ Copier le prompt</button><button type="button" onClick={onDownload}>↓ Télécharger le clip</button></div></div> : <div className="atlas-v4-inline-actions atlas-v4-inline-actions-wide"><button type="button" onClick={onCopy}>▣ Copier le prompt</button>{node.src ? <button type="button" onClick={onDownload}>↓ Télécharger l’image</button> : null}</div>}
    <div className="atlas-v4-relations"><div className="atlas-v4-section-title">RELATIONS <small>3 liens</small></div><div><span>Prompt 04</span><span>Scène 04</span><span>Variante B</span></div></div>
    <div className="atlas-v4-metadata"><div className="atlas-v4-section-title">PROVENANCE</div><p>Image originale · Médias traités localement</p><dl><dt>Format</dt><dd>JPG · 1920 × 1080</dd><dt>Version</dt><dd>video-v2-detailed-transition</dd><dt>Créé localement</dt><dd>Content Atlas V4</dd></dl></div>
  </>;
}

function VariantInspector({ selectedVariant, onChoose, onDuplicate }: { selectedVariant: string; onChoose: (letter: string) => void; onDuplicate: () => void }) {
  return <><div className="atlas-v4-inspector-title"><span className="atlas-v4-inspector-icon violet">◇</span><div><span>VARIANTE</span><h2>Variante {selectedVariant}</h2></div></div><div className="atlas-v4-inspector-preview"><Image src="/production/renovation/09_interieur_parquet.webp" width={520} height={292} alt="Direction visuelle de la variante" /></div><div className="atlas-v4-field"><label htmlFor="atlas-v4-variant-angle">ANGLE</label><input id="atlas-v4-variant-angle" value="Transformation visuelle" readOnly /></div><div className="atlas-v4-field"><label htmlFor="atlas-v4-variant-niche">NICHE</label><input id="atlas-v4-variant-niche" value="Rénovation et restauration" readOnly /></div><div className="atlas-v4-field"><label htmlFor="atlas-v4-variant-subniche">SOUS-NICHE</label><input id="atlas-v4-variant-subniche" value="Maisons oubliées" readOnly /></div><div className="atlas-v4-field"><label htmlFor="atlas-v4-variant-audience">PUBLIC</label><input id="atlas-v4-variant-audience" value="Curieux d’architecture et de restauration" readOnly /></div><div className="atlas-v4-field"><label htmlFor="atlas-v4-variant-status">STATUT</label><select id="atlas-v4-variant-status" defaultValue="en comparaison"><option>en comparaison</option><option>prêt</option><option>validée</option></select></div><div className="atlas-v4-relations"><div className="atlas-v4-section-title">ASSETS LIÉS</div><div><span>Prompt 04</span><span>Images · 9 plans / 5 s</span><span>Clip · 00:05</span></div></div><div className="atlas-v4-action-stack"><button className="atlas-v4-button atlas-v4-button-primary" type="button" onClick={() => onChoose(selectedVariant)}>✓ Choisir la variante {selectedVariant}</button><button className="atlas-v4-button" type="button" onClick={onDuplicate}>▣ Dupliquer la variante</button><button className="atlas-v4-text-button" type="button" onClick={() => onChoose("nouvelle")}>Créer une nouvelle variante</button></div><div className="atlas-v4-decision-note"><span className="atlas-v4-field-label">NOTE DE DÉCISION</span><p>La transformation visuelle est la plus lisible en format vertical.</p><small>Décision locale · maintenant</small></div></>;
}

function LinkList({ links, nodeMap }: { links: AtlasLink[]; nodeMap: Map<string, AtlasNode> }) {
  return <div className="atlas-v4-list-panel"><div className="atlas-v4-inspector-title"><span className="atlas-v4-inspector-icon blue">↗</span><div><span>STRUCTURE</span><h2>Liens du bloc</h2></div></div>{links.length ? links.map((link) => <div className="atlas-v4-link-row" key={link.id}><span>{nodeMap.get(link.from)?.title ?? link.from}</span><b>{link.type}</b><span>{nodeMap.get(link.to)?.title ?? link.to}</span></div>) : <p className="atlas-v4-empty-copy">Aucune relation directe. Active l’outil lien pour connecter ce bloc.</p>}</div>;
}

function HistoryList({ history }: { history: HistoryEntry[] }) {
  return <div className="atlas-v4-list-panel"><div className="atlas-v4-inspector-title"><span className="atlas-v4-inspector-icon violet">◷</span><div><span>TRACE LOCALE</span><h2>Historique</h2></div></div>{history.map((entry, index) => <div className="atlas-v4-history-row" key={`${entry.time}-${index}`}><span /> <div><strong>{entry.text}</strong><small>{entry.time}</small></div></div>)}</div>;
}

function EmptyInspector({ onAdd }: { onAdd: () => void }) {
  return <div className="atlas-v4-empty-inspector"><span>✦</span><h2>Sélectionne un bloc</h2><p>Choisis une carte sur le canvas pour afficher son contenu, ses liens et ses actions.</p><button className="atlas-v4-button atlas-v4-button-primary" type="button" onClick={onAdd}>Ajouter un bloc</button></div>;
}

function VariantComparePanel({ selected, onChoose, onClose }: { selected: string; onChoose: (letter: string) => void; onClose: () => void }) {
  return <div className="atlas-v4-compare-panel" onPointerDown={(event) => event.stopPropagation()}><div className="atlas-v4-compare-head"><strong>COMPARER LES VARIANTES</strong><button type="button" aria-label="Fermer la comparaison" title="Fermer la comparaison" onClick={onClose}>×</button></div><div className="atlas-v4-compare-grid">{[["A", "Curiosité", "8.5", "/production/renovation/12_revelation_finale.webp"], ["B", "Clarté", "9.0", "/production/renovation/09_interieur_parquet.webp"], ["C", "Faisabilité", "8.0", "/production/renovation/11_terrasse_jardin.webp"]].map(([letter, metric, score, src]) => <button type="button" className={`atlas-v4-compare-item ${selected === letter ? "is-selected" : ""}`} key={letter} onClick={() => onChoose(letter)}><span className="atlas-v4-compare-letter">{letter}</span><Image src={src} width={120} height={68} alt="" /><span>{metric}</span><strong>{score}</strong>{letter === "B" ? <small>RECOMMANDÉE</small> : null}</button>)}</div></div>;
}

function LinkPopover({ type, onType, onCreate, onCancel }: { type: LinkType; onType: (type: LinkType) => void; onCreate: () => void; onCancel: () => void }) {
  return <div className="atlas-v4-link-popover" onPointerDown={(event) => event.stopPropagation()}><strong>NOUVEAU LIEN</strong><button type="button" className={type === "Inspire" ? "active" : ""} onClick={() => onType("Inspire")}>✦ Inspire</button><button type="button" className={type === "Produit" ? "active" : ""} onClick={() => onType("Produit")}>⌁ Produit</button><button type="button" className={type === "Référence" ? "active" : ""} onClick={() => onType("Référence")}>↗ Référence</button><small>{type === "Produit" ? "Relie l’idée au prompt de production" : "Choisis le sens de la relation"}</small><div><button type="button" className="atlas-v4-button atlas-v4-button-primary" onClick={onCreate}>Créer le lien</button><button type="button" className="atlas-v4-button" onClick={onCancel}>Annuler</button></div></div>;
}
