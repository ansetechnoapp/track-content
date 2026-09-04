"use client";

import { useEffect, useMemo, useRef, useState, type SyntheticEvent } from "react";
import {
  canonicalizeTikTokUrl,
  blankVideoComparisonProject,
  comparisonToCapCutMarkdown,
  COMPARISON_TIMELINE_PROFILE,
  defaultComparisonSourceA,
  defaultComparisonSourceB,
  defaultVideoComparisonProject,
  sourceKey,
  type ComparisonLayout,
  type ComparisonAudio,
  type ComparisonCapcutSettings,
  type ComparisonPrice,
  type ComparisonSource,
  type ComparisonUsageStatus,
  type ComparisonRightsStatus,
  type VideoComparisonProject,
} from "../domain/video-comparison";
import { makeBlankProductionProject } from "../domain/content-production";
import type { StudioRoute } from "../features/studio/studio-session";
import {
  downloadTextFile,
  productionWorkspace,
  useProductionWorkspace,
} from "../features/production/workspace-store";

type SourceRole = "a" | "b";
type CapcutAutomationResult = {
  projectPath: string;
  draftId: string;
  templateName: string;
  durationSeconds: number;
  videoTrackCount: number;
  textSegmentCount: number;
  textTrackCount?: number;
  timelineProfile?: string;
  emptyVideoTrackCount?: number;
  audioTrackCount: number;
  launched: boolean;
};

const CAPCUT_API_ROOT = "http://127.0.0.1:8789";
const EMPTY_CAPTIONS_TRACK = "data:text/vtt,WEBVTT%0A";

const usageOptions: ComparisonUsageStatus[] = ["à étudier", "étudiée", "utilisée", "publiée"];
const rightsOptions: ComparisonRightsStatus[] = ["inconnu", "à demander", "autorisé", "original"];
const layoutOptions: Array<{ value: ComparisonLayout; label: string }> = [
  { value: "text-only", label: "Texte seul" },
  { value: "split", label: "A en haut · B en bas" },
  { value: "source-a-full", label: "A plein écran" },
  { value: "source-b-full", label: "B plein écran" },
  { value: "source-a-overlay-on-b-full", label: "A incrustée · B plein écran" },
];

const workflowSteps = [
  { number: 1, label: "Liens plateforme", target: "comparison-step-platform" },
  { number: 2, label: "Fichiers locaux", target: "comparison-step-local" },
  { number: 3, label: "Paramètres CapCut", target: "comparison-step-capcut" },
  { number: 4, label: "Audio optionnel", target: "comparison-step-audio" },
  { number: 5, label: "Créer dans CapCut", target: "comparison-step-create" },
];

const capcutMemory = [
  ["0.0B à l’accueil", "Écrire draft_timeline_materials_size et draft_timeline_materials_size_ avec la taille réelle des médias."],
  ["Projet visible mais non ouvrable", "Conserver l’identifiant de timeline du modèle CapCut et son dossier Timelines/<id>, au lieu d’en inventer un nouveau."],
  ["Noms de fichiers trop longs", "Copier les vidéos vers un dossier de travail court et ASCII, tout en conservant les chemins originaux dans Track Content."],
  ["Index CapCut incomplet", "Reprendre une entrée complète du modèle, conserver les séparateurs Windows pour draft_json_file/draft_cover et marquer le brouillon prêt."],
  ["Miniature du modèle", "Générer draft_cover.jpg depuis une image représentative de A et une de B, séparées au centre."],
  ["Écriture concurrente", "Fermer CapCut avant la génération ; le service refuse d’écrire si CapCut est ouvert."],
  ["Accroche mélangée avec la vidéo", "Laisser la piste vidéo basse réellement vide de 0 à 5 s, puis placer A et B sur les pistes supérieures. Ne jamais utiliser de clip transparent comme espaceur."],
] as const;

const capcutMemoryMarkdown = `# Mémoire spéciale — automatisation CapCut du comparatif A ou B\n\n${capcutMemory.map(([problem, resolution], index) => `${index + 1}. ${problem} : ${resolution}`).join("\n")}\n\nRéférentiel : memory/index.md\nCompte rendu détaillé : memory/2026-09-03/01-capcut-comparatif.md`;

function formatPrice(price: ComparisonPrice): string {
  if (price.min === null && price.max === null) return "À chiffrer";
  if (price.min === null) return `≤ ${price.max} ${price.currency}`;
  if (price.max === null) return `≥ ${price.min} ${price.currency}`;
  return `${price.min}–${price.max} ${price.currency}`;
}

function priceIsReady(price: ComparisonPrice): boolean {
  const hasAmount = [price.min, price.max].some((value) => typeof value === "number" && Number.isFinite(value) && value >= 0);
  const region = price.region.trim();
  const assumptions = price.assumptions.trim();
  return hasAmount && Boolean(price.currency.trim()) && Boolean(region) && region.toLocaleLowerCase() !== "à préciser" && Boolean(assumptions) && !assumptions.toLocaleLowerCase().startsWith("décrire les matériaux");
}

function sourceLabel(source: ComparisonSource, role: SourceRole): string {
  return source.label || `Maison ${role.toUpperCase()}`;
}

function sameSource(left: ComparisonSource, right: ComparisonSource): boolean {
  const leftKey = sourceKey(left);
  const rightKey = sourceKey(right);
  return Boolean(leftKey && rightKey && leftKey === rightKey);
}

function hasRealLocalPath(value: string): boolean {
  const path = value.trim();
  return Boolean(path) && !path.startsWith("Fichier choisi dans le navigateur");
}

export default function VideoComparisonBuilder({ projectId = "", onNavigate }: { projectId?: string; onNavigate?: (next: Partial<StudioRoute>) => void } = {}) {
  const workspace = useProductionWorkspace();
  const project = workspace.projects.find((item) => item.projectId === projectId) || workspace.projects.find((item) => !item.archivedAt) || workspace.projects[0];
  const [draft, setDraft] = useState<VideoComparisonProject | null>(null);
  const [previewUrls, setPreviewUrls] = useState<{ a: string; b: string }>({ a: "", b: "" });
  const [previewSegmentId, setPreviewSegmentId] = useState("");
  const [registryQuery, setRegistryQuery] = useState("");
  const [notice, setNotice] = useState("");
  const [previewErrors, setPreviewErrors] = useState<{ a: boolean; b: boolean }>({ a: false, b: false });
  const [capcutAutomation, setCapcutAutomation] = useState<"idle" | "uploading" | "creating" | "done" | "error">("idle");
  const [capcutResult, setCapcutResult] = useState<CapcutAutomationResult | null>(null);
  const [workflowStep, setWorkflowStep] = useState(1);
  const [audioPreviewUrl, setAudioPreviewUrl] = useState("");
  const [introMotionPreviewUrl, setIntroMotionPreviewUrl] = useState("");
  const previewVideoA = useRef<HTMLVideoElement>(null);
  const previewVideoB = useRef<HTMLVideoElement>(null);

  useEffect(() => {
    if (!project) return;
    // This mirrors the hydrated workspace record into local editing state.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setDraft(project.comparison || defaultVideoComparisonProject());
    setPreviewErrors({ a: false, b: false });
  }, [project]);

  useEffect(() => () => {
    if (previewUrls.a) URL.revokeObjectURL(previewUrls.a);
    if (previewUrls.b) URL.revokeObjectURL(previewUrls.b);
  }, [previewUrls.a, previewUrls.b]);

  useEffect(() => () => {
    if (audioPreviewUrl) URL.revokeObjectURL(audioPreviewUrl);
  }, [audioPreviewUrl]);

  useEffect(() => () => {
    if (introMotionPreviewUrl) URL.revokeObjectURL(introMotionPreviewUrl);
  }, [introMotionPreviewUrl]);

  const registryMatches = useMemo(() => {
    if (!project || !draft) return { a: [], b: [] };
    const otherProjects = workspace.projects.filter((item) => item.projectId !== project.projectId);
    const findMatches = (source: ComparisonSource) => otherProjects.flatMap((item) => {
      const sources = item.comparison ? [item.comparison.sourceA, item.comparison.sourceB] : [];
      return sources.some((candidate) => sameSource(candidate, source)) ? [item] : [];
    });
    return { a: findMatches(draft.sourceA), b: findMatches(draft.sourceB) };
  }, [draft, project, workspace.projects]);

  const registryEntries = useMemo(() => workspace.projects.flatMap((item) => item.comparison ? [
    { projectId: item.projectId, projectTitle: item.title, role: "A" as const, source: item.comparison.sourceA },
    { projectId: item.projectId, projectTitle: item.title, role: "B" as const, source: item.comparison.sourceB },
  ] : []), [workspace.projects]);
  const registryResults = useMemo(() => {
    const query = registryQuery.trim().toLocaleLowerCase();
    if (!query) return [];
    return registryEntries.filter((entry) => [entry.source.label, entry.source.canonicalUrl, entry.source.videoId, entry.source.creator, entry.source.fileName, entry.projectTitle].some((value) => value.toLocaleLowerCase().includes(query))).slice(0, 12);
  }, [registryEntries, registryQuery]);

  const selectedSegment = draft?.timeline.find((segment) => segment.id === previewSegmentId) || draft?.timeline[0];
  const selectedSegmentId = selectedSegment?.id;
  const selectedSourceAStartSeconds = selectedSegment?.sourceAStartSeconds;
  const selectedSourceBStartSeconds = selectedSegment?.sourceBStartSeconds;
  const selectedLayout = selectedSegment?.layout || "split";
  const canPrepare = Boolean(draft && draft.sourceA.canonicalUrl && draft.sourceB.canonicalUrl && draft.hook.trim() && draft.reveal.trim() && draft.cta.trim());
  const pricesReady = Boolean(draft && priceIsReady(draft.priceA) && priceIsReady(draft.priceB));
  const audioReady = Boolean(draft && (!draft.audio.enabled || hasRealLocalPath(draft.audio.localPath)));
  const introMotionReady = Boolean(draft && (!draft.introMotion.enabled || hasRealLocalPath(draft.introMotion.localPath)));
  const canAutomateCapcut = Boolean(canPrepare && pricesReady && audioReady && introMotionReady && draft && hasRealLocalPath(draft.sourceA.localPath) && hasRealLocalPath(draft.sourceB.localPath) && capcutAutomation !== "uploading" && capcutAutomation !== "creating");
  const rightsWarning = draft && [draft.sourceA, draft.sourceB].some((source) => source.rightsStatus !== "autorisé" && source.rightsStatus !== "original");

  useEffect(() => {
    if (!selectedSegmentId || selectedSourceAStartSeconds === undefined || selectedSourceBStartSeconds === undefined) return;
    if (previewVideoA.current?.readyState && previewVideoA.current.readyState >= 1) previewVideoA.current.currentTime = selectedSourceAStartSeconds;
    if (previewVideoB.current?.readyState && previewVideoB.current.readyState >= 1) previewVideoB.current.currentTime = selectedSourceBStartSeconds;
  }, [selectedSegmentId, selectedSourceAStartSeconds, selectedSourceBStartSeconds]);

  if (!workspace.hydrated || !draft) {
    return <section className="comparison-builder comparison-builder-loading" aria-busy="true"><p>Ouverture du comparateur…</p></section>;
  }
  if (!project) {
    return <section className="comparison-builder"><p>Crée d’abord un projet vidéo dans Production.</p></section>;
  }
  const currentDraft = draft as VideoComparisonProject;

  function markDraftEdited(current: VideoComparisonProject, patch: Partial<VideoComparisonProject>): VideoComparisonProject {
    return {
      ...current,
      ...patch,
      planStatus: "brouillon",
      capcutProjectPath: "",
      capcutDraftId: "",
      capcutCreatedAt: "",
      capcutTimelineProfile: undefined,
      updatedAt: new Date().toISOString(),
    };
  }

  function updateDraft(patch: Partial<VideoComparisonProject>) {
    setCapcutResult(null);
    setDraft((current) => current ? markDraftEdited(current, patch) : current);
    setNotice("");
  }

  function updateSource(role: SourceRole, patch: Partial<ComparisonSource>) {
    setDraft((current) => {
      if (!current) return current;
      const key = role === "a" ? "sourceA" : "sourceB";
      const otherKey = role === "a" ? "sourceB" : "sourceA";
      const nextSource = { ...current[key], ...patch };
      const nextOther = patch.placement ? { ...current[otherKey], placement: patch.placement === "top" ? "bottom" : "top" } : current[otherKey];
      return markDraftEdited(current, { [key]: nextSource, [otherKey]: nextOther });
    });
    setCapcutResult(null);
    setNotice("");
  }

  function updatePrice(role: SourceRole, patch: Partial<ComparisonPrice>) {
    setDraft((current) => {
      if (!current) return current;
      const key = role === "a" ? "priceA" : "priceB";
      return markDraftEdited(current, { [key]: { ...current[key], ...patch } });
    });
    setCapcutResult(null);
    setNotice("");
  }

  function updateAudio(patch: Partial<ComparisonAudio>) {
    setCapcutResult(null);
    setDraft((current) => current ? markDraftEdited(current, { audio: { ...current.audio, ...patch } }) : current);
    setNotice("");
  }

  function updateCapcutSettings(patch: Partial<ComparisonCapcutSettings>) {
    setCapcutResult(null);
    setDraft((current) => current ? markDraftEdited(current, { capcutSettings: { ...current.capcutSettings, ...patch } }) : current);
    setNotice("");
  }

  function updateUrl(role: SourceRole, value: string) {
    const normalized = canonicalizeTikTokUrl(value);
    updateSource(role, { canonicalUrl: normalized.url, videoId: normalized.videoId });
  }

  async function handleFile(role: SourceRole, file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setPreviewUrls((current) => {
      const old = current[role];
      if (old) URL.revokeObjectURL(old);
      return { ...current, [role]: url };
    });
    setPreviewErrors((current) => ({ ...current, [role]: false }));
    updateSource(role, { fileName: file.name, localPath: `Fichier choisi dans le navigateur · ${file.name}` });
    setCapcutAutomation("uploading");
    setNotice(`Copie locale de la source ${role.toUpperCase()} en cours…`);
    try {
      const form = new FormData();
      form.set("role", role);
      form.set("file", file);
      const response = await fetch(`${CAPCUT_API_ROOT}/api/capcut/comparison/source`, { method: "POST", body: form });
      const payload = await response.json().catch(() => ({})) as { error?: string; source?: { fileName?: string; path?: string; durationSeconds?: number; width?: number; height?: number } };
      if (!response.ok) throw new Error(payload.error || "La copie locale de la source a échoué.");
      const source = payload.source || {};
      updateSource(role, {
        fileName: source.fileName || file.name,
        localPath: source.path || "",
        durationSeconds: Number.isFinite(Number(source.durationSeconds)) ? Number(source.durationSeconds) : null,
        width: Number(source.width) || null,
        height: Number(source.height) || null,
      });
      setCapcutAutomation("idle");
      setNotice(`Source ${role.toUpperCase()} copiée localement et prête pour CapCut.`);
    } catch (cause) {
      setCapcutAutomation("error");
      setNotice(cause instanceof Error ? cause.message : "La copie locale de la source a échoué.");
    }
  }

  async function handleAudioFile(file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setAudioPreviewUrl((current) => {
      if (current) URL.revokeObjectURL(current);
      return url;
    });
    updateAudio({ enabled: true, fileName: file.name, localPath: `Fichier choisi dans le navigateur · ${file.name}` });
    setCapcutAutomation("uploading");
    setNotice("Copie locale de l’audio en cours…");
    try {
      const form = new FormData();
      form.set("file", file);
      const response = await fetch(`${CAPCUT_API_ROOT}/api/capcut/comparison/audio`, { method: "POST", body: form });
      const payload = await response.json().catch(() => ({})) as { error?: string; audio?: { fileName?: string; path?: string; durationSeconds?: number } };
      if (!response.ok) throw new Error(payload.error || "La copie locale de l’audio a échoué.");
      const audio = payload.audio || {};
      updateAudio({ enabled: true, fileName: audio.fileName || file.name, localPath: audio.path || "", durationSeconds: Number.isFinite(Number(audio.durationSeconds)) ? Number(audio.durationSeconds) : null });
      setCapcutAutomation("idle");
      setNotice("Audio copié localement et prêt à être placé dans CapCut.");
    } catch (cause) {
      setCapcutAutomation("error");
      setNotice(cause instanceof Error ? cause.message : "La copie locale de l’audio a échoué.");
    }
  }

  async function handleIntroMotionFile(file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setIntroMotionPreviewUrl((current) => {
      if (current) URL.revokeObjectURL(current);
      return url;
    });
    updateDraft({ introMotion: { ...currentDraft.introMotion, enabled: true, fileName: file.name, localPath: `Fichier choisi dans le navigateur · ${file.name}` } });
    setCapcutAutomation("uploading");
    setNotice("Copie locale de l’intro motion en cours…");
    try {
      const form = new FormData();
      form.set("file", file);
      const response = await fetch(`${CAPCUT_API_ROOT}/api/capcut/comparison/intro-motion`, { method: "POST", body: form });
      const payload = await response.json().catch(() => ({})) as { error?: string; introMotion?: { fileName?: string; path?: string; durationSeconds?: number; width?: number; height?: number } };
      if (!response.ok) throw new Error(payload.error || "La copie locale de l’intro motion a échoué.");
      const introMotion = payload.introMotion || {};
      updateDraft({ introMotion: { ...currentDraft.introMotion, enabled: true, fileName: introMotion.fileName || file.name, localPath: introMotion.path || "", durationSeconds: Number.isFinite(Number(introMotion.durationSeconds)) ? Number(introMotion.durationSeconds) : null, width: Number(introMotion.width) || null, height: Number(introMotion.height) || null } });
      setCapcutAutomation("idle");
      setNotice("Intro motion copiée localement et prête à être placée dans CapCut de 0 à 5 s.");
    } catch (cause) {
      setCapcutAutomation("error");
      setNotice(cause instanceof Error ? cause.message : "La copie locale de l’intro motion a échoué.");
    }
  }

  function updateVideoMetadata(role: SourceRole, event: SyntheticEvent<HTMLVideoElement>) {
    const video = event.currentTarget;
    updateSource(role, {
      durationSeconds: Number.isFinite(video.duration) ? Number(video.duration.toFixed(2)) : null,
      width: video.videoWidth || null,
      height: video.videoHeight || null,
    });
  }

  function reuseSource(role: SourceRole, source: ComparisonSource) {
    updateSource(role, { ...source, sourceId: `comparison-source-${role}`, placement: role === "a" ? "top" : "bottom", usageStatus: source.usageStatus === "à étudier" ? "étudiée" : source.usageStatus });
    setRegistryQuery("");
    setNotice(`Source ${role.toUpperCase()} reprise depuis le registre. Vérifie les droits avant publication.`);
  }

  function save() {
    const saved: VideoComparisonProject = { ...currentDraft, updatedAt: new Date().toISOString() };
    productionWorkspace.setProjects((current) => current.map((item) => item.projectId === project.projectId ? { ...item, comparison: saved, updatedAt: saved.updatedAt } : item));
    setDraft(saved);
    setNotice("Comparatif enregistré dans le projet et disponible pour les recherches futures.");
  }

  async function copyPlan() {
    const plan = comparisonToCapCutMarkdown(currentDraft, project.title);
    try {
      await navigator.clipboard.writeText(plan);
      setNotice("Plan CapCut copié. Tu peux le coller dans tes notes de montage.");
    } catch {
      setNotice("Copie bloquée par le navigateur. Utilise Télécharger le plan.");
    }
  }

  async function copyMemory() {
    try {
      await navigator.clipboard.writeText(capcutMemoryMarkdown);
      setNotice("Mémoire CapCut copiée.");
    } catch {
      setNotice("Copie bloquée par le navigateur. Utilise Télécharger la mémoire.");
    }
  }

  function prepareForCapCut() {
    const prepared: VideoComparisonProject = {
      ...currentDraft,
      planStatus: "prêt pour CapCut",
      capcutProjectPath: "",
      capcutDraftId: "",
      capcutCreatedAt: "",
      capcutTimelineProfile: undefined,
      updatedAt: new Date().toISOString(),
    };
    setCapcutResult(null);
    setDraft(prepared);
    productionWorkspace.setProjects((current) => current.map((item) => item.projectId === project.projectId ? { ...item, comparison: prepared, updatedAt: prepared.updatedAt } : item));
    setNotice("Plan enregistré. Complète les deux estimations pour activer la création automatique dans CapCut.");
  }

  async function createCapcutProject() {
    if (!canAutomateCapcut) return;
    setCapcutAutomation("creating");
    setCapcutResult(null);
    setNotice("CapCut prépare le nouveau brouillon : contrôle des vidéos, copie du modèle et écriture de la timeline…");
    try {
      const response = await fetch(`${CAPCUT_API_ROOT}/api/capcut/comparison/create`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title: project.title, comparison: currentDraft, launch: true }),
      });
      const payload = await response.json().catch(() => ({})) as { error?: string; result?: CapcutAutomationResult };
      if (!response.ok) throw new Error(payload.error || "La création du brouillon CapCut a échoué.");
      const result = payload.result as CapcutAutomationResult;
      const updated: VideoComparisonProject = {
        ...currentDraft,
        planStatus: "monté dans CapCut",
        capcutProjectPath: result.projectPath,
        capcutDraftId: result.draftId,
        capcutCreatedAt: new Date().toISOString(),
        capcutTimelineProfile: result.timelineProfile === COMPARISON_TIMELINE_PROFILE ? COMPARISON_TIMELINE_PROFILE : undefined,
        updatedAt: new Date().toISOString(),
      };
      setDraft(updated);
      productionWorkspace.setProjects((current) => current.map((item) => item.projectId === project.projectId ? { ...item, comparison: updated, updatedAt: updated.updatedAt } : item));
      setCapcutResult(result);
      setCapcutAutomation("done");
      setNotice(result.launched ? "Projet CapCut créé et ouvert automatiquement dans l’éditeur." : "Projet CapCut créé et enregistré. Ouvre CapCut pour le retrouver dans les brouillons locaux.");
    } catch (cause) {
      setCapcutAutomation("error");
      setNotice(cause instanceof Error ? cause.message : "La création du brouillon CapCut a échoué.");
    }
  }

  function updateSegment(id: string, patch: Partial<VideoComparisonProject["timeline"][number]>) {
    updateDraft({ timeline: currentDraft.timeline.map((segment) => segment.id === id ? { ...segment, ...patch } : segment) });
  }

  function addSegment() {
    const previous = currentDraft.timeline[currentDraft.timeline.length - 1];
    const start = previous?.endSeconds || 0;
    updateDraft({ timeline: [...currentDraft.timeline, { id: `comparison-segment-${Date.now()}`, startSeconds: start, endSeconds: start + 5, layout: "split", caption: "Nouveau plan", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" }] });
  }

  function createNewComparison() {
    const next = makeBlankProductionProject(`comparatif-constructions-${Date.now()}`, "Nouveau comparatif de constructions");
    const prepared = {
      ...next,
      niche: "Construction / micro-habitat",
      contentType: "Comparaison A/B",
      format: "Vidéo verticale 9:16",
      comparison: blankVideoComparisonProject(),
    };
    productionWorkspace.setProjects((current) => [prepared, ...current]);
    onNavigate?.({ environment: "tools", tool: "comparison", projectId: prepared.projectId });
    setNotice("Nouveau comparatif créé. Remplace les deux sources puis complète les prix.");
  }

  function goToWorkflowStep(step: number) {
    const next = Math.min(workflowSteps.length, Math.max(1, step));
    setWorkflowStep(next);
    const target = document.getElementById(workflowSteps[next - 1].target);
    target?.scrollIntoView({ behavior: "smooth", block: "start" });
  }

  function defaultLocalPreviewUrl(role: SourceRole, source: ComparisonSource): string {
    const reference = role === "a" ? defaultComparisonSourceA() : defaultComparisonSourceB();
    if (source.canonicalUrl !== reference.canonicalUrl || source.fileName !== reference.fileName) return "";
    return `/api/video/local-source?key=${role}`;
  }

  function previewDownloadUrl(value: string): string {
    return value.startsWith("/api/video/local-source") ? `${value}&download=1` : value;
  }

  function renderSource(role: SourceRole) {
    const source = role === "a" ? currentDraft.sourceA : currentDraft.sourceB;
    const matches = role === "a" ? registryMatches.a : registryMatches.b;
    return (
      <article className="comparison-source-card">
        <div className="comparison-source-heading">
          <div><span className="comparison-eyebrow">SOURCE {role.toUpperCase()}</span><h3>{sourceLabel(source, role)}</h3></div>
          <span className={`comparison-placement comparison-placement-${source.placement}`}>{source.placement === "top" ? "Haut" : "Bas"}</span>
        </div>
        <label>Nom affiché<input value={source.label} onChange={(event) => updateSource(role, { label: event.target.value })} /></label>
        <label>URL TikTok<input value={source.canonicalUrl} onChange={(event) => updateUrl(role, event.target.value)} placeholder="https://www.tiktok.com/@.../video/..." />{source.canonicalUrl ? <a className="comparison-source-link" href={source.canonicalUrl} target="_blank" rel="noreferrer">Ouvrir la référence TikTok ↗</a> : null}</label>
        <p className="comparison-help">ID vidéo détecté : <code>{source.videoId || "à détecter"}</code></p>
        <div className="comparison-form-grid">
          <label>Créateur<input value={source.creator} onChange={(event) => updateSource(role, { creator: event.target.value })} /></label>
          <label>Statut d’utilisation<select value={source.usageStatus} onChange={(event) => updateSource(role, { usageStatus: event.target.value as ComparisonUsageStatus })}>{usageOptions.map((value) => <option key={value}>{value}</option>)}</select></label>
          <label>Droits documentés<select value={source.rightsStatus} onChange={(event) => updateSource(role, { rightsStatus: event.target.value as ComparisonRightsStatus })}>{rightsOptions.map((value) => <option key={value}>{value}</option>)}</select></label>
          <label>Placement par défaut<select value={source.placement} onChange={(event) => updateSource(role, { placement: event.target.value as "top" | "bottom" })}><option value="top">A en haut</option><option value="bottom">B en bas</option></select></label>
        </div>
        <div className={`comparison-registry ${matches.length || source.usageStatus !== "à étudier" ? "has-match" : ""}`}>
          <strong>{matches.length ? `Déjà retrouvée dans ${matches.length} projet${matches.length > 1 ? "s" : ""}` : source.usageStatus === "à étudier" ? "Pas encore retrouvée dans un autre projet" : `Statut enregistré : ${source.usageStatus}`}</strong>
          {matches.length ? <span>{matches.map((item) => item.title).join(" · ")}</span> : <span>{source.usageStatus === "à étudier" ? "Enregistre ce comparatif pour que cette URL soit retrouvable à l’avenir." : "Mets à jour le statut après chaque étude, utilisation ou publication."}</span>}
        </div>
      </article>
    );
  }

  function renderLocalSource(role: SourceRole) {
    const source = role === "a" ? currentDraft.sourceA : currentDraft.sourceB;
    const preview = previewUrls[role];
    const localPreview = defaultLocalPreviewUrl(role, source);
    const previewSource = preview || localPreview;
    const previewFailed = previewErrors[role];
    return (
      <article className="comparison-source-card comparison-local-source-card">
        <div className="comparison-source-heading"><div><span className="comparison-eyebrow">FICHIER LOCAL {role.toUpperCase()}</span><h3>{sourceLabel(source, role)}</h3></div><span className="comparison-placement comparison-placement-local">MP4</span></div>
        <label>Chemin local à injecter dans CapCut<textarea value={source.localPath} onChange={(event) => updateSource(role, { localPath: event.target.value })} rows={3} placeholder="C:\\chemin\\vers\\la-video.mp4" /></label>
        <label className="comparison-file-picker">Choisir un MP4 depuis cette interface<input type="file" accept="video/*,.mp4" onChange={(event) => handleFile(role, event.target.files?.[0])} /></label>
        <div className="comparison-source-meta"><span>{source.fileName || "Nom de fichier à renseigner"}</span><span>{source.width && source.height ? `${source.width}×${source.height}` : "dimensions à contrôler"}</span><span>{source.durationSeconds ? `${source.durationSeconds} s` : "durée à contrôler"}</span></div>
        {previewSource && !previewFailed ? <div className="comparison-source-preview-wrap"><video className="comparison-source-preview" src={previewSource} controls muted playsInline onLoadedMetadata={(event) => updateVideoMetadata(role, event)} onError={() => setPreviewErrors((current) => ({ ...current, [role]: true }))}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} /></video><a className="comparison-source-download" href={previewDownloadUrl(previewSource)} download>Ouvrir / télécharger depuis l’interface ↗</a></div> : <div className="comparison-source-empty">{previewFailed ? "L’aperçu local n’a pas pu être ouvert. Choisis le MP4 ci-dessus pour le recopier localement." : "Choisis le MP4 pour vérifier l’aperçu ici."}</div>}
        <label>Notes de provenance<textarea value={source.notes} onChange={(event) => updateSource(role, { notes: event.target.value })} rows={2} /></label>
      </article>
    );
  }

  function renderIntroMotion() {
    const intro = currentDraft.introMotion;
    return (
      <article className="comparison-source-card comparison-intro-motion-card">
        <div className="comparison-source-heading"><div><span className="comparison-eyebrow">INTRO MOTION RÉELLE</span><h3>{intro.label}</h3></div><span className="comparison-placement comparison-placement-local">0–5 s</span></div>
        <p className="comparison-help">Place cette vidéo de la femme entre les deux maisons sur la piste basse de 0 à 5 s. Ses deux textes d’introduction restent dans l’image ; CapCut n’ajoutera donc pas une accroche en doublon.</p>
        <label className="comparison-capcut-options"><span><input type="checkbox" checked={intro.enabled} onChange={(event) => updateDraft({ introMotion: { ...intro, enabled: event.target.checked } })} /> Utiliser cette intro motion dans le nouveau brouillon CapCut</span></label>
        <label>Nom affiché<input value={intro.label} onChange={(event) => updateDraft({ introMotion: { ...intro, label: event.target.value } })} /></label>
        <label>Chemin local à injecter dans CapCut<textarea value={intro.localPath} onChange={(event) => updateDraft({ introMotion: { ...intro, localPath: event.target.value } })} rows={3} placeholder="C:\\chemin\\vers\\intro-motion.webm" /></label>
        <label className="comparison-file-picker">Choisir la vidéo motion depuis cette interface<input type="file" accept="video/*,.mp4,.webm" onChange={(event) => void handleIntroMotionFile(event.target.files?.[0])} /></label>
        <div className="comparison-source-meta"><span>{intro.fileName || "Aucune intro motion sélectionnée"}</span><span>{intro.width && intro.height ? `${intro.width}×${intro.height}` : "dimensions à contrôler"}</span><span>{intro.durationSeconds ? `${intro.durationSeconds} s` : "durée à contrôler"}</span><span>{intro.enabled ? "Intro active" : "Intro ignorée"}</span></div>
        {introMotionPreviewUrl ? <div className="comparison-source-preview-wrap"><video className="comparison-source-preview" src={introMotionPreviewUrl} controls muted playsInline><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} /></video><a className="comparison-source-download" href={introMotionPreviewUrl} download={intro.fileName || "intro-motion-femme-maisons"}>Ouvrir / télécharger depuis l’interface ↗</a></div> : null}
        <label>Notes de provenance<textarea value={intro.notes} onChange={(event) => updateDraft({ introMotion: { ...intro, notes: event.target.value } })} rows={2} /></label>
      </article>
    );
  }

  function renderPrice(role: SourceRole) {
    const price = role === "a" ? currentDraft.priceA : currentDraft.priceB;
    return (
      <article className="comparison-price-card">
        <div className="comparison-card-heading"><div><span className="comparison-eyebrow">MAISON {role.toUpperCase()}</span><h3>{formatPrice(price)}</h3></div><span className="comparison-confidence">Confiance {price.confidence}</span></div>
        <div className="comparison-form-grid comparison-price-fields">
          <label>Minimum<input type="number" min="0" value={price.min ?? ""} onChange={(event) => updatePrice(role, { min: event.target.value === "" ? null : Number(event.target.value) })} placeholder="ex. 25000" /></label>
          <label>Maximum<input type="number" min="0" value={price.max ?? ""} onChange={(event) => updatePrice(role, { max: event.target.value === "" ? null : Number(event.target.value) })} placeholder="ex. 45000" /></label>
          <label>Devise<input value={price.currency} onChange={(event) => updatePrice(role, { currency: event.target.value.toUpperCase() })} /></label>
          <label>Région<input value={price.region} onChange={(event) => updatePrice(role, { region: event.target.value })} /></label>
          <label>Niveau de confiance<select value={price.confidence} onChange={(event) => updatePrice(role, { confidence: event.target.value as ComparisonPrice["confidence"] })}><option>inconnue</option><option>faible</option><option>moyenne</option><option>élevée</option></select></label>
        </div>
        <label>Hypothèses obligatoires<textarea value={price.assumptions} onChange={(event) => updatePrice(role, { assumptions: event.target.value })} rows={3} /></label>
        <div className="comparison-form-grid"><label>Comprend<input value={price.includes} onChange={(event) => updatePrice(role, { includes: event.target.value })} /></label><label>Ne comprend pas<input value={price.excludes} onChange={(event) => updatePrice(role, { excludes: event.target.value })} /></label></div>
        <p className="comparison-help">Présente une fourchette et ses hypothèses, jamais un prix réel inventé à partir d’une vidéo.</p>
      </article>
    );
  }

  return (
    <section className="comparison-builder">
      <header className="comparison-builder-header">
        <div><p className="comparison-eyebrow">OUTIL DE PRODUCTION · CAPCUT AUTO · 0 €</p><h1>Comparateur de deux constructions</h1><p>Prépare une vidéo A/B lisible et reproduis le montage CapCut de référence : accroche texte seule pendant 5 s, alternance toutes les 3 s entre vue partagée et plein écran, puis textes de fin.</p></div>
        <div className="comparison-header-actions"><button type="button" className="comparison-button comparison-button-primary" onClick={save}>Enregistrer dans le projet</button><button type="button" className="comparison-button" onClick={createNewComparison}>Nouveau comparatif</button><button type="button" className="comparison-button" onClick={() => void copyPlan()}>Copier le plan CapCut</button><button type="button" className="comparison-button" onClick={() => downloadTextFile(`${project.projectId}-comparatif-capcut.md`, comparisonToCapCutMarkdown(currentDraft, project.title), "text/markdown")}>Télécharger le plan</button><button type="button" className="comparison-button" onClick={() => void copyMemory()}>Copier la mémoire</button><button type="button" className="comparison-button" onClick={() => downloadTextFile("memory-index.md", capcutMemoryMarkdown, "text/markdown")}>Télécharger la mémoire</button><a className="comparison-button comparison-button-dark" href="https://www.capcut.com/" target="_blank" rel="noreferrer">Ouvrir CapCut ↗</a></div>
      </header>

      <div className="comparison-notice" role="status"><span>{currentDraft.planStatus}</span><p>Un clic crée un nouveau brouillon local CapCut sans modifier tes projets existants. CapCut doit être fermé pendant l’écriture.</p>{notice ? <strong>{notice}</strong> : null}</div>
      <details className="comparison-memory"><summary>Mémoire spéciale : erreurs CapCut déjà résolues</summary><div className="comparison-memory-body">{capcutMemory.map(([problem, resolution]) => <div key={problem}><strong>{problem}</strong><p>{resolution}</p></div>)}<p className="comparison-help">Le référentiel est <code>memory/index.md</code> et le détail du jour est dans <code>memory/2026-09-03/01-capcut-comparatif.md</code>. La mémoire peut être copiée ou téléchargée depuis les boutons en haut.</p></div></details>
      {rightsWarning ? <div className="comparison-warning" role="alert"><strong>Droits non confirmés.</strong> Les deux URL et les fichiers sont tracés, mais ne publie pas la vidéo tant que l’autorisation/licence n’est pas documentée.</div> : null}

      <nav className="comparison-workflow-steps" aria-label="Étapes de préparation CapCut">{workflowSteps.map((step) => <button type="button" key={step.number} className={`comparison-workflow-step ${workflowStep === step.number ? "is-active" : ""}`} onClick={() => goToWorkflowStep(step.number)}><span>{String(step.number).padStart(2, "0")}</span><strong>{step.label}</strong></button>)}</nav>

      <section id="comparison-step-platform" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 1 · LIENS PLATEFORME</span><h2>Garder les références retrouvables</h2></div><p>Le lien TikTok est l’identifiant de recherche. Il permet de voir plus tard si cette vidéo a déjà été étudiée, utilisée ou publiée.</p></div><div className="comparison-registry-search"><label>Rechercher une source déjà étudiée<input value={registryQuery} onChange={(event) => setRegistryQuery(event.target.value)} placeholder="URL, ID TikTok, créateur, fichier…" /></label>{registryQuery.trim() ? <div className="comparison-registry-results" role="listbox" aria-label="Résultats du registre">{registryResults.length ? registryResults.map((entry) => <div className="comparison-registry-result" key={`${entry.projectId}-${entry.role}`}><div><strong>{entry.source.label}</strong><span>{entry.source.videoId || entry.source.canonicalUrl} · {entry.projectTitle} · Source {entry.role}</span></div><div><button type="button" className="comparison-button" onClick={() => reuseSource("a", entry.source)}>Reprendre en A</button><button type="button" className="comparison-button" onClick={() => reuseSource("b", entry.source)}>Reprendre en B</button></div></div>) : <p>Aucun résultat dans les comparatifs enregistrés.</p>}</div> : <p className="comparison-help">La recherche porte sur les comparatifs enregistrés dans tes projets. Enregistre cette fiche pour qu’elle apparaisse ici plus tard.</p>}</div><div className="comparison-source-grid">{renderSource("a")}{renderSource("b")}</div></section>

      <section id="comparison-step-local" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 2 · FICHIERS LOCAUX</span><h2>Relier les MP4 au montage</h2></div><p>Renseigne le chemin local ou choisis le fichier ici. Les fichiers choisis sont recopiés dans l’espace de travail pour que l’injection CapCut reste reproductible.</p></div><div className="comparison-source-grid">{renderLocalSource("a")}{renderLocalSource("b")}</div><div className="comparison-intro-motion-grid">{renderIntroMotion()}</div></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">02 · ESTIMATION PRUDENTE</span><h2>Quel prix pour chaque maison ?</h2></div><p>Complète les montants seulement avec une région, des hypothèses et un niveau de confiance visibles à l’écran.</p></div><div className="comparison-price-grid">{renderPrice("a")}{renderPrice("b")}</div></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">03 · NARRATION</span><h2>Retenir l’attention avant la révélation</h2></div><p>Ne révèle pas quelle maison correspond à quel prix pendant les cinq premières secondes.</p></div><div className="comparison-copy-grid"><label><span>Accroche · 0 à 5 s</span><textarea value={currentDraft.hook} onChange={(event) => updateDraft({ hook: event.target.value })} rows={4} /></label><label><span>Révélation des prix</span><textarea value={currentDraft.reveal} onChange={(event) => updateDraft({ reveal: event.target.value })} rows={4} /></label><label><span>Appel à l’action final</span><textarea value={currentDraft.cta} onChange={(event) => updateDraft({ cta: event.target.value })} rows={4} /></label></div><div className="comparison-form-grid comparison-notes-grid"><label>Voix off<textarea value={currentDraft.voiceOverNote} onChange={(event) => updateDraft({ voiceOverNote: event.target.value })} rows={3} /></label><label>Musique / droits<textarea value={currentDraft.musicNote} onChange={(event) => updateDraft({ musicNote: event.target.value })} rows={3} /></label></div></section>

      <section id="comparison-step-capcut" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 3 · PARAMÈTRES CAPCUT</span><h2>Définir le brouillon à générer</h2></div><p>Ces réglages sont écrits dans le nouveau projet CapCut et suivent la structure observée : 1080×1920, 30 fps, intro motion ou texte seul pendant 5 s, blocs vidéo de 3 s et textes finaux.</p></div><div className="comparison-form-grid comparison-capcut-settings-grid"><label>Largeur<input type="number" min="1" value={currentDraft.capcutSettings.width} onChange={(event) => updateCapcutSettings({ width: Number(event.target.value) })} /></label><label>Hauteur<input type="number" min="1" value={currentDraft.capcutSettings.height} onChange={(event) => updateCapcutSettings({ height: Number(event.target.value) })} /></label><label>Images par seconde<input type="number" min="1" step="1" value={currentDraft.capcutSettings.frameRate} onChange={(event) => updateCapcutSettings({ frameRate: Number(event.target.value) })} /></label></div><div className="comparison-capcut-options"><label><input type="checkbox" checked={currentDraft.capcutSettings.sourceAudioMuted} onChange={(event) => updateCapcutSettings({ sourceAudioMuted: event.target.checked })} /> Couper l’audio original des deux vidéos</label><label><input type="checkbox" checked={currentDraft.capcutSettings.addTextOverlays} onChange={(event) => updateCapcutSettings({ addTextOverlays: event.target.checked })} /> Ajouter automatiquement les prix et le CTA comme textes CapCut</label><label><input type="checkbox" checked={currentDraft.capcutSettings.openAfterCreate} onChange={(event) => updateCapcutSettings({ openAfterCreate: event.target.checked })} /> Lancer CapCut après la création</label></div><div className="comparison-capcut-checklist"><strong>Réglage appliqué</strong><span>☑ Nouveau brouillon séparé des projets existants</span>{currentDraft.introMotion.enabled ? <span>☑ Intro motion réelle de 0 à 5 s sur la piste basse, sans accroche dupliquée</span> : <span>☑ Accroche texte seule de 0 à 5 s</span>}<span>☑ Cycle après l’introduction : partagé → A plein écran → partagé → B plein écran, 3 s chacun</span><span>☑ A et B avancent ensemble dans leur chronologie</span><span>☑ Textes de fin de 53 à 61 s sur deux pistes CapCut</span></div></section>

      <section id="comparison-step-audio" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 4 · AUDIO OPTIONNEL</span><h2>Ajouter une voix ou une musique si disponible</h2></div><p>Sans fichier audio, l’étape est simplement ignorée. Avec un fichier local, il est copié puis ajouté automatiquement comme piste audio CapCut.</p></div><div className="comparison-audio-card"><label className="comparison-audio-toggle"><input type="checkbox" checked={currentDraft.audio.enabled} onChange={(event) => updateAudio({ enabled: event.target.checked })} /> Ajouter cet audio au brouillon</label><label>Chemin local de l’audio<textarea value={currentDraft.audio.localPath} onChange={(event) => updateAudio({ localPath: event.target.value })} rows={3} placeholder="C:\\chemin\\vers\\voix-off.mp3" /></label><label className="comparison-file-picker">Choisir un fichier audio depuis cette interface<input type="file" accept="audio/*,.wav,.mp3,.m4a,.flac,.ogg,.opus,.aac,.webm" onChange={(event) => void handleAudioFile(event.target.files?.[0])} /></label><div className="comparison-source-meta"><span>{currentDraft.audio.fileName || "Aucun audio sélectionné"}</span><span>{currentDraft.audio.durationSeconds ? `${currentDraft.audio.durationSeconds} s` : "durée à contrôler"}</span><span>{currentDraft.audio.enabled ? "Audio actif" : "Audio ignoré"}</span></div>{audioPreviewUrl ? <div className="comparison-audio-preview"><audio controls src={audioPreviewUrl}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} />Ton navigateur ne peut pas lire cet audio.</audio><a className="comparison-source-download" href={audioPreviewUrl} download={currentDraft.audio.fileName || "audio-comparatif"}>Ouvrir / télécharger depuis l’interface ↗</a></div> : null}<div className="comparison-form-grid comparison-audio-fields"><label>Début dans la timeline (s)<input type="number" min="0" step="0.1" value={currentDraft.audio.startSeconds} onChange={(event) => updateAudio({ startSeconds: Number(event.target.value) })} /></label><label>Volume<input type="number" min="0" max="1" step="0.05" value={currentDraft.audio.volume} onChange={(event) => updateAudio({ volume: Number(event.target.value) })} /></label><label>Fondu entrée (s)<input type="number" min="0" step="0.1" value={currentDraft.audio.fadeInSeconds} onChange={(event) => updateAudio({ fadeInSeconds: Number(event.target.value) })} /></label><label>Fondu sortie (s)<input type="number" min="0" step="0.1" value={currentDraft.audio.fadeOutSeconds} onChange={(event) => updateAudio({ fadeOutSeconds: Number(event.target.value) })} /></label><label>Droits audio<select value={currentDraft.audio.rightsStatus} onChange={(event) => updateAudio({ rightsStatus: event.target.value as ComparisonAudio["rightsStatus"] })}><option>inconnu</option><option>à demander</option><option>autorisé</option><option>original</option></select></label></div><label>Notes audio<textarea value={currentDraft.audio.notes} onChange={(event) => updateAudio({ notes: event.target.value })} rows={2} /></label></div></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">PRÉVISUALISATION</span><h2>Vérifier le rythme avant la création</h2></div><div className="comparison-preview-controls"><label>Plan à regarder<select value={selectedSegment?.id || ""} onChange={(event) => setPreviewSegmentId(event.target.value)}>{currentDraft.timeline.map((segment) => <option key={segment.id} value={segment.id}>{segment.startSeconds}–{segment.endSeconds} s · {segment.caption}</option>)}</select></label></div></div><div className={`comparison-preview comparison-preview-${selectedLayout}`}><div className="comparison-preview-video comparison-preview-a">{previewUrls.a || defaultLocalPreviewUrl("a", currentDraft.sourceA) ? <video ref={previewVideoA} src={previewUrls.a || defaultLocalPreviewUrl("a", currentDraft.sourceA)} controls muted playsInline onLoadedMetadata={(event) => { if (selectedSegment) event.currentTarget.currentTime = selectedSegment.sourceAStartSeconds; }}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} /></video> : <span>Maison A<br /><small>charge le MP4 ci-dessus</small></span>}</div><div className="comparison-preview-video comparison-preview-b">{previewUrls.b || defaultLocalPreviewUrl("b", currentDraft.sourceB) ? <video ref={previewVideoB} src={previewUrls.b || defaultLocalPreviewUrl("b", currentDraft.sourceB)} controls muted playsInline onLoadedMetadata={(event) => { if (selectedSegment) event.currentTarget.currentTime = selectedSegment.sourceBStartSeconds; }}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src={EMPTY_CAPTIONS_TRACK} /></video> : <span>Maison B<br /><small>charge le MP4 ci-dessus</small></span>}</div>{selectedLayout === "text-only" ? <div className="comparison-preview-empty-state">{currentDraft.introMotion.enabled ? "Intro motion sur la piste CapCut" : "Texte CapCut uniquement"}<br /><small>{currentDraft.introMotion.enabled ? "La vidéo réelle couvre les 0 à 5 s" : "Aucune vidéo sur ce passage"}</small></div> : null}<div className="comparison-preview-label">{selectedSegment?.caption || "A en haut · B en bas"}</div></div><p className="comparison-help">Le plan sélectionné positionne automatiquement les deux lecteurs au bon instant. {currentDraft.introMotion.enabled ? "L’intro motion réelle couvre les cinq premières secondes ;" : "Après les 5 s d’accroche,"} le cycle alterne vue partagée, A plein écran, vue partagée et B plein écran pendant 3 s chacun. Les deux sources avancent ensemble, restent muettes, puis les textes finaux sont superposés sur deux pistes.</p></section>

      <section id="comparison-step-create" className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">ÉTAPE 5 · CRÉATION AUTOMATIQUE</span><h2>Tout mettre en place dans CapCut</h2></div><button type="button" className="comparison-button comparison-button-primary" onClick={addSegment}>+ Ajouter un plan</button></div><div className="comparison-timeline-table"><div className="comparison-timeline-head"><span>Temps</span><span>Disposition</span><span>Texte / intention</span><span>Départ A / B</span><span>Action</span></div>{currentDraft.timeline.map((segment) => <div className="comparison-timeline-row" key={segment.id}><div className="comparison-time-fields"><input type="number" min="0" step="0.1" value={segment.startSeconds} onChange={(event) => updateSegment(segment.id, { startSeconds: Number(event.target.value) })} aria-label="Début en secondes" /><span>→</span><input type="number" min="0" step="0.1" value={segment.endSeconds} onChange={(event) => updateSegment(segment.id, { endSeconds: Number(event.target.value) })} aria-label="Fin en secondes" /></div><select value={segment.layout} onChange={(event) => updateSegment(segment.id, { layout: event.target.value as ComparisonLayout })}>{layoutOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select><label className="comparison-inline-field"><span className="sr-only">Texte du plan</span><input value={segment.caption} onChange={(event) => updateSegment(segment.id, { caption: event.target.value })} /></label><div className="comparison-time-fields"><input type="number" min="0" step="0.1" value={segment.sourceAStartSeconds} onChange={(event) => updateSegment(segment.id, { sourceAStartSeconds: Number(event.target.value) })} aria-label="Départ source A" /><span>/</span><input type="number" min="0" step="0.1" value={segment.sourceBStartSeconds} onChange={(event) => updateSegment(segment.id, { sourceBStartSeconds: Number(event.target.value) })} aria-label="Départ source B" /></div><button type="button" className="comparison-icon-button" onClick={() => updateDraft({ timeline: currentDraft.timeline.filter((item) => item.id !== segment.id) })} aria-label={`Supprimer ${segment.caption}`}>×</button><textarea className="comparison-timeline-note" value={segment.note} onChange={(event) => updateSegment(segment.id, { note: event.target.value })} rows={2} placeholder="Note CapCut" /></div>)}</div><div className="comparison-capcut-checklist"><strong>Ce qui sera créé automatiquement dans CapCut</strong><span>☑ Nouveau projet local distinct</span>{currentDraft.introMotion.enabled ? <span>☑ Intro motion de la femme sur la piste basse pendant 0 à 5 s</span> : <span>☑ Accroche de 0 à 5 s sur texte seul</span>}<span>☑ Alternance vue partagée / plein écran toutes les 3 s</span><span>☑ A en haut et B en bas sur les plans partagés</span><span>☑ A et B avancent ensemble dans leur chronologie</span><span>☑ Textes de fin séparés sur deux pistes CapCut</span><span>☑ Audio optionnel injecté s’il est activé et fourni</span></div><div className="comparison-capcut-actions"><button type="button" className="comparison-button" disabled={!canPrepare} onClick={prepareForCapCut}>Enregistrer le plan</button><button type="button" className="comparison-button comparison-button-dark comparison-prepare-button" disabled={!canAutomateCapcut} onClick={() => void createCapcutProject()}>{capcutAutomation === "uploading" ? "Copie des fichiers…" : capcutAutomation === "creating" ? "Création dans CapCut…" : "Créer et ouvrir dans CapCut"}</button></div>{!canAutomateCapcut ? <p className="comparison-help">Pour activer l’automatisation : renseigne les deux URLs, les textes, un chemin local réel pour chaque MP4. Si l’intro motion ou l’audio sont activés, leurs chemins locaux sont également nécessaires, avec les deux estimations de prix et leurs hypothèses.</p> : null}{capcutResult || currentDraft.capcutProjectPath ? <div className="comparison-capcut-result" role="status"><strong>Projet CapCut généré</strong><span>{capcutResult?.videoTrackCount || 2} pistes vidéo · {capcutResult?.audioTrackCount || 0} piste audio · {capcutResult?.textSegmentCount || 3} textes · {capcutResult?.textTrackCount || 2} pistes texte · {Math.round((capcutResult?.durationSeconds || currentDraft.targetDurationSeconds) * 10) / 10} s</span><code>{capcutResult?.projectPath || currentDraft.capcutProjectPath}</code><small>{capcutResult?.launched ? "CapCut a été ouvert automatiquement sur ce brouillon." : "Ouvre CapCut pour retrouver ce brouillon local."}</small></div> : null}</section>
    </section>
  );
}
