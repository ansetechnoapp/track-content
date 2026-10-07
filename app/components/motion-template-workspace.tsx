"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import dynamic from "next/dynamic";
import { Download, ImagePlus, SquarePen, Trash2 } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ChangeEvent, type ClipboardEvent, type DragEvent } from "react";
import type { createToolRun } from "../domain/tools-workspace";
import { failureMessage } from "../features/production/failure-message";
import {
  createTemplateVideoDraft,
  durationInFrames,
  ensureTemplateDraftSlotCount,
  expectedImageCount,
  getMotionTemplate,
  MOTION_TEMPLATE_CATALOG,
  MOTION_TEMPLATE_CATEGORIES,
  MOTION_TEMPLATE_FORMATS,
  motionTemplateDimensions,
  MOTION_TEMPLATE_FPS,
  MOTION_TEMPLATE_MAX_DURATION_SECONDS,
  MOTION_TEMPLATE_MIN_DURATION_SECONDS,
  motionTemplateEffectLabel,
  motionTemplateImageModeLabel,
  motionTemplateMotionLabel,
  motionTemplateMotionProfileLabel,
  motionTemplateFormatLabel,
  motionTemplateTransitionLabel,
  normalizeTemplateVideoDraft,
  resizeTemplateDraft,
  runTemplatePreflight,
  switchTemplateDraft,
  switchTemplateImageMode,
  templateVideoManifest,
  type MotionTemplateDefinition,
  type MotionTemplateBackgroundMode,
  type MotionTemplateFormat,
  type MotionTemplateImageMode,
  type MotionTemplatePipeline,
  type TemplateVideoDraft,
} from "../domain/motion-template-catalog";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { motionSnapshotChanged, selectMotionSnapshot } from "../store/motion-slice";
import { useCreateHyperFramesMotionRenderMutation, useCreateToolsArtifactMutation, useHyperFramesRenderQuery } from "../store/api";
import { toolRunUpserted } from "../store/tools-slice";

const MotionHyperFramesPreview = dynamic(() => import("./motion-hyperframes-preview"), { ssr: false });

const MEDIA_BASE_URL = "/api/motion/media";
const SUPPORTED_IMAGE_TYPES = new Set(["image/png", "image/jpeg", "image/webp"]);
type WorkspaceTab = "templates" | "editor" | "advanced";
type TemplateCatalogTab = "specialized" | "motion";

type Props = {
  projectId?: string;
  linkedDraftId?: string;
  toolId: "motion-hyperframes";
  activeTab: WorkspaceTab;
  onTabChange: (tab: WorkspaceTab) => void;
  onStatus?: (message: string) => void;
};

function dataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error || new Error("image-read"));
    reader.onload = () => resolve(typeof reader.result === "string" ? reader.result : "");
    reader.readAsDataURL(file);
  });
}

function imageSize(source: string): Promise<{ width: number; height: number }> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve({ width: image.naturalWidth, height: image.naturalHeight });
    image.onerror = () => reject(new Error("image-decode"));
    image.src = source;
  });
}

function videoSize(source: string): Promise<{ width: number; height: number; durationSeconds: number }> {
  return new Promise((resolve, reject) => {
    const video = document.createElement("video");
    video.preload = "metadata";
    video.onloadedmetadata = () => resolve({ width: video.videoWidth, height: video.videoHeight, durationSeconds: Number.isFinite(video.duration) ? Math.max(0, video.duration) : 0 });
    video.onerror = () => reject(new Error("video-decode"));
    video.src = source;
  });
}

function downloadText(content: string, name: string) {
  const url = URL.createObjectURL(new Blob([content], { type: "application/json" }));
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = name;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function mediaUrl(assetId: string, projectId = ""): string {
  return assetId ? `${MEDIA_BASE_URL}/${encodeURIComponent(assetId)}${projectId ? `?projectId=${encodeURIComponent(projectId)}` : ""}` : "";
}

function mediaDownloadUrl(assetId: string, projectId = ""): string {
  const url = mediaUrl(assetId, projectId);
  return url ? `${url}${url.includes("?") ? "&" : "?"}download=1` : "";
}

async function postLocalMedia(payload: Record<string, unknown>): Promise<Response> {
  let lastError: unknown;
  for (let attempt = 0; attempt < 3; attempt += 1) {
    try {
      return await fetch(MEDIA_BASE_URL, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
    } catch (error) {
      lastError = error;
      if (attempt < 2) await new Promise((resolve) => window.setTimeout(resolve, 500 * (attempt + 1)));
    }
  }
  throw new Error(lastError instanceof TypeError
    ? "Le service média local est indisponible. Relancez le serveur local puis réessayez."
    : "Impossible de contacter le service média local.");
}

function SlotImage({ src, alt }: { src: string; alt: string }) {
  // These are project-local media URLs; next/image cannot optimize the local service origin.
  // eslint-disable-next-line @next/next/no-img-element
  return <img src={src} alt={alt} loading="lazy" decoding="async" />;
}

function TemplateMotionThumbnail({ template }: { template: MotionTemplateDefinition }) {
  return <span className={`motion-template-thumb layout-${template.layout} effect-${template.effect} motion-${template.motion} automation-${template.automation.mode}`} aria-hidden="true">
    <i /><i /><i /><b /><u />
  </span>;
}

function TemplateRecipe({ template }: { template: MotionTemplateDefinition }) {
  return <span className="motion-template-recipe">
    <span title={`Profil propre : ${motionTemplateMotionProfileLabel(template.motionProfile)}`}>Mouvement · {motionTemplateMotionLabel(template.motion)} — {motionTemplateMotionProfileLabel(template.motionProfile)}</span>
    <span>Transition · {motionTemplateTransitionLabel(template.transition)}</span>
    <span>Effet · {motionTemplateEffectLabel(template.effect)}</span>
    <span>Auto · {template.automation.label}</span>
    {template.pipeline ? <span>Chaîne · {template.pipeline.stages.length} outils</span> : null}
  </span>;
}

function TemplateCard({ template, selected, onSelect }: { template: MotionTemplateDefinition; selected: boolean; onSelect: (templateId: string) => void }) {
  return <button type="button" className={`motion-template-card ${selected ? "selected" : ""}`} onClick={() => onSelect(template.id)}>
    <TemplateMotionThumbnail template={template} />
    <span className="motion-template-card-category">{template.categoryName}</span>
    <span className={`motion-template-card-type ${template.pipeline ? "pipeline" : ""}`}>{template.pipeline ? `Chaîne multi-outils · ${template.pipeline.stages.length} outils` : "Template Motion"}</span>
    <strong>{template.name}</strong>
    <TemplateRecipe template={template} />
    <small>{template.description}</small>
    <em>{LAYOUT_TEXT[template.layout]} · 9:16 / 16:9</em>
  </button>;
}

function TemplateCollection({ title, eyebrow, description, templates, selectedId, onSelect }: { title: string; eyebrow: string; description: string; templates: MotionTemplateDefinition[]; selectedId: string; onSelect: (templateId: string) => void }) {
  return <section className="motion-template-collection" aria-labelledby={`motion-template-collection-${eyebrow.toLocaleLowerCase().replaceAll(" ", "-")}`}>
    <header className="motion-template-collection-head">
      <div><span className="motion-template-kicker">{eyebrow}</span><h3 id={`motion-template-collection-${eyebrow.toLocaleLowerCase().replaceAll(" ", "-")}`}>{title}</h3><p>{description}</p></div>
      <span className="motion-template-collection-count">{templates.length}</span>
    </header>
    <div className="motion-template-grid">{templates.map((item) => <TemplateCard key={item.id} template={item} selected={item.id === selectedId} onSelect={onSelect} />)}</div>
  </section>;
}

function automationLevelLabel(level: MotionTemplateDefinition["automation"]["level"]): string {
  return level === "advanced" ? "Avancé" : level === "guided" ? "Guidé" : "Direct";
}

function TemplatePipeline({ pipeline }: { pipeline: MotionTemplatePipeline }) {
  return <section className="motion-template-pipeline" aria-label={pipeline.label}>
    <div className="motion-template-pipeline-head"><div><span className="motion-template-kicker">CHAÎNE INTÉGRÉE · {pipeline.stages.length} OUTILS</span><h3>{pipeline.label}</h3><p>{pipeline.description}</p></div><span className="motion-template-pipeline-badge">{pipeline.id === "audio-centered-card-chain" ? "Audio + texte + fond → MP4" : "Images fournies → MP4"}</span></div>
    <div className="motion-template-pipeline-grid">{pipeline.stages.map((stage, index) => <article className="motion-template-pipeline-stage" key={stage.id}><span className="motion-template-pipeline-index">{String(index + 1).padStart(2, "0")}</span><strong>{stage.label}</strong><small>{stage.role}</small><em>{stage.output}</em><span className={stage.activation === "toujours" ? "motion-template-stage-mode always" : "motion-template-stage-mode module"}>{stage.activation === "toujours" ? "Chaîne" : "Module"}</span></article>)}</div>
  </section>;
}

export default function MotionTemplateWorkspace({ projectId = "", linkedDraftId = "", toolId, activeTab, onTabChange, onStatus }: Props) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const storedSnapshot = useAppSelector((state) => selectMotionSnapshot(state, projectId));
  const storedDraft = storedSnapshot?.hyperframesTemplateVideo ?? storedSnapshot?.templateVideo;
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const [createHyperFramesRender] = useCreateHyperFramesMotionRenderMutation();
  const [draft, setDraft] = useState<TemplateVideoDraft>(() => createTemplateVideoDraft());
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("all");
  const [catalogTab, setCatalogTab] = useState<TemplateCatalogTab>("motion");
  const [hydratedProjectId, setHydratedProjectId] = useState("");
  const [status, setStatus] = useState("Prêt · choisissez un template");
  const [rendering, setRendering] = useState(false);
  const [hyperFramesRenderId, setHyperFramesRenderId] = useState("");
  const [activeSlot, setActiveSlot] = useState(0);
  const [dragging, setDragging] = useState(false);
  const [selectMode, setSelectMode] = useState(false);
  const [selectedSlots, setSelectedSlots] = useState<number[]>([]);
  const [bulkDeleting, setBulkDeleting] = useState(false);
  const storedSnapshotRef = useRef(storedSnapshot);
  const promptPurgeProjectRef = useRef("");
  const activeProjectIdRef = useRef(projectId);
  const hyperFramesOperationRef = useRef<ReturnType<typeof createToolRun> | null>(null);
  const hyperFramesSettingsRef = useRef<{ quality: "preview" | "final"; imageCount: number; templateId: string; imageMode: string; format: string; durationSeconds: number; width: number; height: number } | null>(null);
  const hyperFramesArtifactedIdRef = useRef("");
  const { currentData: hyperFramesRender } = useHyperFramesRenderQuery(hyperFramesRenderId, { skip: !hyperFramesRenderId, pollingInterval: hyperFramesRenderId ? 2000 : 0 });

  const template = getMotionTemplate(draft.templateId);
  const projectMediaBaseUrl = projectId ? `${MEDIA_BASE_URL}?projectId=${encodeURIComponent(projectId)}` : MEDIA_BASE_URL;
  const preflight = useMemo(() => runTemplatePreflight(draft), [draft]);
  const visibleSlotEntries = useMemo(() => {
    const entries = draft.slots.map((slot, index) => ({ slot, index }));
    if (draft.imageMode !== "provided-images") return entries;
    const supplied = entries.filter(({ slot }) => Boolean(slot.mediaId));
    return supplied.length ? supplied : entries.slice(0, 1);
  }, [draft]);
  const visibleTemplates = useMemo(() => {
    const normalized = query.trim().toLocaleLowerCase();
    return MOTION_TEMPLATE_CATALOG.filter((item) => {
      const categoryMatch = category === "all" || item.categoryId === category;
      const queryMatch = !normalized || `${item.name} ${item.description} ${item.tags.join(" ")}`.toLocaleLowerCase().includes(normalized);
      return categoryMatch && queryMatch;
    });
  }, [category, query]);
  const pipelineTemplates = visibleTemplates.filter((item) => Boolean(item.pipeline));
  const standardTemplates = visibleTemplates.filter((item) => !item.pipeline);

  useEffect(() => { storedSnapshotRef.current = storedSnapshot; }, [storedSnapshot]);
  useLayoutEffect(() => { activeProjectIdRef.current = projectId; }, [projectId]);

  useEffect(() => {
    if (!projectId || hydratedProjectId === projectId) return;
    const saved = storedDraft ? normalizeTemplateVideoDraft(storedDraft) : createTemplateVideoDraft();
    const timer = window.setTimeout(() => {
      setDraft(saved);
      setHydratedProjectId(projectId);
      setSelectMode(false);
      setSelectedSlots([]);
      setStatus(saved.imageMode === "provided-images"
         ? `Prêt · ${saved.durationSeconds} s · ${saved.slots.filter((slot) => Boolean(slot.mediaId)).length} image(s) fournie(s)`
         : `Prêt · ${saved.durationSeconds} s · ${expectedImageCount(saved.durationSeconds)} images à fournir`);
    }, 0);
    return () => window.clearTimeout(timer);
  }, [hydratedProjectId, projectId, storedDraft]);

  useEffect(() => {
    if (!projectId || hydratedProjectId !== projectId) return;
    const snapshot = storedSnapshotRef.current || { version: 2 as const, selectedKey: "", montage: [], format: "9:16" as const, drafts: {} };
    const templateDraft = normalizeTemplateVideoDraft(draft);
    const nextSnapshot = { ...snapshot, version: 2 as const, hyperframesTemplateVideo: templateDraft, hyperframesSelectedTemplateId: draft.templateId, hyperframesWorkspaceTab: activeTab };
    dispatch(motionSnapshotChanged({ projectId, snapshot: nextSnapshot }));
  }, [activeTab, dispatch, draft, hydratedProjectId, projectId]);

  useEffect(() => {
    if (!projectId || hydratedProjectId !== projectId || promptPurgeProjectRef.current === projectId) return;
    const targetProjectId = projectId;
    promptPurgeProjectRef.current = targetProjectId;
    void fetch(`/api/tools/artifacts/purge-motion-prompts?projectId=${encodeURIComponent(targetProjectId)}`, {
      method: "POST",
      cache: "no-store",
    }).then(async (response) => {
      if (response.ok) return;
      const payload = await response.json().catch(() => null) as { error?: unknown } | null;
      throw new Error(failureMessage(payload, `Le service local a répondu HTTP ${response.status}.`));
    }).catch((cause: unknown) => {
      if (promptPurgeProjectRef.current === targetProjectId) promptPurgeProjectRef.current = "";
      if (activeProjectIdRef.current !== targetProjectId) return;
      setStatus(`Le nettoyage des anciens prompts n’a pas été confirmé. Recharge l’espace pour réessayer. ${failureMessage(cause, "Le service média local est indisponible.")}`);
    });
  }, [hydratedProjectId, projectId]);

  const setStatusMessage = useCallback((message: string) => {
    setStatus(message);
    onStatus?.(message);
  }, [onStatus]);

  const setStatusForProject = useCallback((targetProjectId: string, message: string) => {
    if (activeProjectIdRef.current === targetProjectId) setStatusMessage(message);
  }, [setStatusMessage]);

  useEffect(() => {
    const operation = hyperFramesOperationRef.current;
    const settings = hyperFramesSettingsRef.current;
    const render = hyperFramesRender;
    if (!operation || !settings || !render) return;
    if (render.status === "queued" || render.status === "running") {
      dispatch(toolRunUpserted({ ...operation, status: "running", proof: { phase: render.phase, progress: render.progress, jobId: render.jobId }, updatedAt: new Date().toISOString() }));
      setStatusForProject(operation.projectId, `${render.phase} · ${Math.round(render.progress * 100)} %`);
      return;
    }
    if (render.status === "failed") {
      const message = render.error || "Le rendu Motion HyperFrames a échoué.";
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { jobId: render.jobId, persisted: false }, updatedAt: new Date().toISOString() }));
      hyperFramesOperationRef.current = null;
      hyperFramesSettingsRef.current = null;
      // This effect closes the local render state when the external HyperFrames job reports failure.
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setRendering(false);
      setStatusForProject(operation.projectId, message);
      return;
    }
    if (render.status !== "completed" || !render.output || hyperFramesArtifactedIdRef.current === render.jobId) return;
    hyperFramesArtifactedIdRef.current = render.jobId;
    void createToolsArtifact({
      projectId: operation.projectId,
      toolId: "motion-hyperframes",
      name: render.output.fileName,
      kind: "video",
      mimeType: "video/mp4",
      data: { downloadUrl: render.output.mp4Url, previewUrl: render.output.mp4Url, webmUrl: render.output.webmUrl, renderId: render.jobId, quality: settings.quality },
      metadata: { templateId: settings.templateId, imageMode: settings.imageMode, format: settings.format, width: settings.width, height: settings.height, fps: MOTION_TEMPLATE_FPS, durationSeconds: settings.durationSeconds, imageCount: settings.imageCount, quality: settings.quality },
      artifactId: `${operation.operationId}-video`,
    }).unwrap().then((artifact) => {
      dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true, jobId: render.jobId }, updatedAt: new Date().toISOString() }));
      setStatusForProject(operation.projectId, `MP4 HyperFrames ${settings.quality === "preview" ? "aperçu" : "final"} terminé · disponible dans les résultats`);
    }).catch((cause) => {
      hyperFramesArtifactedIdRef.current = "";
      const message = `Le rendu HyperFrames est terminé, mais le MP4 n’a pas été inscrit dans les résultats : ${failureMessage(cause, "échec de persistance")}`;
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { persisted: false, jobId: render.jobId }, updatedAt: new Date().toISOString() }));
      setStatusForProject(operation.projectId, message);
    }).finally(() => {
      hyperFramesOperationRef.current = null;
      hyperFramesSettingsRef.current = null;
      setRendering(false);
    });
  }, [createToolsArtifact, dispatch, hyperFramesRender, setStatusForProject]);

  function selectTemplate(templateId: string) {
    const selected = getMotionTemplate(templateId);
    const currentDuration = draft.durationSeconds;
    setDraft((current) => switchTemplateDraft(current, selected.id));
    setActiveSlot(0);
    setSelectMode(false);
    setSelectedSlots([]);
    onTabChange("editor");
    setStatusMessage(draft.imageMode === "provided-images"
      ? `Template « ${selected.name} » sélectionné · images fournies conservées`
      : `Template « ${selected.name} » sélectionné · ${expectedImageCount(currentDuration)} images attendues`);
  }

  function updateDuration(value: string) {
    if (!value.trim()) return;
    const next = Number(value);
    if (!Number.isFinite(next)) return;
    const resized = resizeTemplateDraft(draft, next);
    setDraft(resized);
    setActiveSlot((current) => Math.min(current, resized.slots.length - 1));
    setSelectMode(false);
    setSelectedSlots([]);
    setStatusMessage(resized.imageMode === "provided-images"
      ? `${resized.durationSeconds} s · ${resized.slots.filter((slot) => Boolean(slot.mediaId)).length} image(s) fournies · durée répartie`
      : `${resized.durationSeconds} s · ${expectedImageCount(resized.durationSeconds)} images attendues`);
  }

  function updateImageMode(imageMode: MotionTemplateImageMode) {
    if (draft.imageMode === imageMode) return;
    const next = switchTemplateImageMode(draft, imageMode);
    setDraft(next);
    setActiveSlot(0);
    setStatusMessage(`${motionTemplateImageModeLabel(imageMode)} sélectionné`);
  }

  function updateFormat(format: MotionTemplateFormat) {
    setDraft((current) => ({ ...current, format, updatedAt: new Date().toISOString() }));
    setStatusMessage(`${motionTemplateFormatLabel(format)} sélectionné`);
  }

  function updateBackgroundMode(backgroundMode: MotionTemplateBackgroundMode) {
    setDraft((current) => ({ ...current, backgroundMode, updatedAt: new Date().toISOString() }));
    setStatusMessage(backgroundMode === "video" ? "Fond vidéo sélectionné · importez une vidéo" : "Série d’images sélectionnée comme fond");
  }

  function updateSlot(index: number, patch: Partial<TemplateVideoDraft["slots"][number]>) {
    setDraft((current) => ({ ...current, slots: current.slots.map((slot, slotIndex) => slotIndex === index ? { ...slot, ...patch } : slot), updatedAt: new Date().toISOString() }));
  }

  function updateAutomation(patch: Partial<Pick<TemplateVideoDraft, "automationText" | "automationAnchor" | "automationVariant">>) {
    setDraft((current) => ({ ...current, ...patch, updatedAt: new Date().toISOString() }));
  }

  async function uploadOne(file: File, slotIndex: number, targetProjectId: string) {
    if (!targetProjectId || activeProjectIdRef.current !== targetProjectId) throw new Error("Import annulé : le projet actif a changé.");
    if (!SUPPORTED_IMAGE_TYPES.has(file.type.toLowerCase())) throw new Error("Format image non pris en charge. Utilisez PNG, JPEG ou WebP.");
    if (file.size > 10 * 1024 * 1024) throw new Error(`${file.name} dépasse 10 Mo.`);
    const source = await dataUrl(file);
    const size = await imageSize(source);
    const response = await postLocalMedia({ projectId: targetProjectId, fileName: file.name, dataUrl: source, width: size.width, height: size.height });
    const body = await response.json().catch(() => null) as { assetId?: string; error?: string } | null;
    if (!response.ok || !body?.assetId) throw new Error(body?.error || "Le stockage local des images est indisponible.");
    if (activeProjectIdRef.current !== targetProjectId) throw new Error("Import annulé : le projet actif a changé.");
    updateSlot(slotIndex, { mediaId: body.assetId, mediaName: file.name, width: size.width, height: size.height, aspectRatio: Number((size.width / size.height).toFixed(4)) });
  }

  async function uploadBackgroundVideo(file: File) {
    const targetProjectId = projectId;
    if (!targetProjectId) return setStatusMessage("Sélectionnez d’abord un projet Studio actif");
    if (!/video\/(?:mp4|webm)/i.test(file.type)) return setStatusMessage("Sélectionnez un fichier vidéo MP4 ou WebM");
    if (file.size > 10 * 1024 * 1024) return setStatusMessage("La vidéo de fond dépasse 10 Mo · utilisez un proxy court");
    try {
      const source = await dataUrl(file);
      const size = await videoSize(source);
      const response = await postLocalMedia({ projectId: targetProjectId, fileName: file.name, dataUrl: source, width: size.width, height: size.height, durationSeconds: size.durationSeconds });
      const body = await response.json().catch(() => null) as { assetId?: string; error?: string } | null;
      if (!response.ok || !body?.assetId) throw new Error(body?.error || "Le stockage local de la vidéo est indisponible.");
      if (activeProjectIdRef.current !== targetProjectId) throw new Error("Import annulé : le projet actif a changé.");
      setDraft((current) => ({ ...current, backgroundMode: "video", backgroundVideoAssetId: body.assetId || "", backgroundVideoName: file.name, backgroundVideoDurationSeconds: size.durationSeconds, updatedAt: new Date().toISOString() }));
      setStatusForProject(targetProjectId, `Fond vidéo importé · ${file.name}`);
    } catch (error) {
      setStatusForProject(targetProjectId, error instanceof Error ? error.message : "Import vidéo impossible");
    }
  }

  async function uploadAudio(file: File) {
    const targetProjectId = projectId;
    if (!targetProjectId) return setStatusMessage("Sélectionnez d’abord un projet Studio actif");
    if (!file.type.startsWith("audio/")) return setStatusMessage("Sélectionnez un fichier audio MP3, WAV ou OGG");
    if (file.size > 10 * 1024 * 1024) return setStatusMessage("L’audio dépasse 10 Mo · utilisez une narration compressée");
    try {
      const source = await dataUrl(file);
      const response = await postLocalMedia({ projectId: targetProjectId, fileName: file.name, dataUrl: source, width: 0, height: 0 });
      const body = await response.json().catch(() => null) as { assetId?: string; error?: string } | null;
      if (!response.ok || !body?.assetId) throw new Error(body?.error || "Le stockage local de l’audio est indisponible.");
      if (activeProjectIdRef.current !== targetProjectId) throw new Error("Import annulé : le projet actif a changé.");
      setDraft((current) => ({ ...current, voiceAssetId: body.assetId || "", voiceName: file.name, updatedAt: new Date().toISOString() }));
      setStatusForProject(targetProjectId, `Audio importé · ${file.name}`);
    } catch (error) {
      setStatusForProject(targetProjectId, error instanceof Error ? error.message : "Import audio impossible");
    }
  }

  async function importImageFiles(files: File[], importStartIndex: number, sourceLabel: string) {
    if (!files.length) return;
    const targetProjectId = projectId;
    if (!targetProjectId) return setStatusMessage("Sélectionnez d’abord un projet Studio actif");
    let imported = 0;
    const importedIndices: number[] = [];
    try {
      for (const [offset, file] of files.entries()) {
        if (activeProjectIdRef.current !== targetProjectId) throw new Error("Import annulé : le projet actif a changé.");
        const index = importStartIndex + offset;
        if (draft.imageMode === "provided-images") setDraft((current) => ensureTemplateDraftSlotCount(current, index + 1));
        if (draft.imageMode !== "provided-images" && index >= draft.slots.length) break;
        await uploadOne(file, index, targetProjectId);
        imported += 1;
        importedIndices.push(index);
      }
      const newlyFilled = importedIndices.filter((index) => !draft.slots[index]?.mediaId).length;
      setStatusForProject(targetProjectId, draft.imageMode === "provided-images"
        ? `${imported} image(s) ${sourceLabel} · durée répartie automatiquement`
        : `${imported} image(s) ${sourceLabel} · ${Math.min(preflight.expectedImageCount, preflight.imageCount + newlyFilled)}/${preflight.expectedImageCount}`);
    } catch (error) {
      setStatusForProject(targetProjectId, error instanceof Error ? error.message : "Import d’image impossible");
    }
  }

  async function importImages(event: ChangeEvent<HTMLInputElement>, startIndex?: number) {
    const files = Array.from(event.target.files || []);
    event.target.value = "";
    if (!files.length) return;
    const importStartIndex = startIndex ?? (draft.imageMode === "provided-images"
      ? Math.max(-1, ...draft.slots.map((slot, index) => slot.mediaId ? index : -1)) + 1
      : activeSlot);
    await importImageFiles(files, importStartIndex, "importée(s)");
  }

  async function pasteFromClipboard(slotIndex: number) {
    if (!navigator.clipboard?.read) {
      setStatusMessage("Le collage direct n’est pas disponible · utilisez Ctrl+V dans le storyboard");
      return;
    }
    try {
      setActiveSlot(slotIndex);
      const items = await navigator.clipboard.read();
      for (const item of items) {
        const imageType = item.types.find((type) => SUPPORTED_IMAGE_TYPES.has(type.toLowerCase()));
        if (!imageType) continue;
        const blob = await item.getType(imageType);
        const extension = imageType.split("/")[1] || "png";
        await importImageFiles([new File([blob], `image-collee.${extension}`, { type: imageType })], slotIndex, "collée(s)");
        return;
      }
      setStatusMessage("Aucune image trouvée dans le presse-papiers");
    } catch (error) {
      setStatusMessage(error instanceof Error && error.name === "NotAllowedError"
        ? "Accès au presse-papiers refusé · autorisez-le puis réessayez"
        : "Impossible de coller cette image");
    }
  }

  async function handlePaste(event: ClipboardEvent<HTMLElement>) {
    const files = Array.from(event.clipboardData.files || []).filter((file) => SUPPORTED_IMAGE_TYPES.has(file.type.toLowerCase()));
    if (!files.length) return;
    event.preventDefault();
    await importImageFiles([files[0]], activeSlot, "collée(s)");
  }

  async function handleDrop(event: DragEvent<HTMLDivElement>) {
    event.preventDefault();
    setDragging(false);
    const files = Array.from(event.dataTransfer.files || []).filter((file) => SUPPORTED_IMAGE_TYPES.has(file.type.toLowerCase()));
    if (!files.length) return;
    const importStartIndex = draft.imageMode === "provided-images"
      ? Math.max(-1, ...draft.slots.map((slot, index) => slot.mediaId ? index : -1)) + 1
      : activeSlot;
    await importImageFiles(files, importStartIndex, "importée(s) par glisser-déposer");
  }

  async function deleteSlotMedia(slotIndex: number, { confirm = true }: { confirm?: boolean } = {}): Promise<boolean> {
    const slot = draft.slots[slotIndex];
    if (!slot?.mediaId || !projectId) {
      setStatusMessage("Aucune image à supprimer sur cet emplacement");
      return false;
    }
    if (confirm && !window.confirm(`Supprimer l’image « ${slot.mediaName || slot.mediaId} » de l’emplacement ${slotIndex + 1} ?`)) return false;
    const targetProjectId = projectId;
    try {
      const response = await fetch(`${MEDIA_BASE_URL}/${encodeURIComponent(slot.mediaId)}?projectId=${encodeURIComponent(targetProjectId)}`, { method: "DELETE" });
      const body = await response.json().catch(() => null) as { deleted?: string; error?: string } | null;
      if (!response.ok) throw new Error(body?.error || "Suppression impossible · le service média local est peut-être hors ligne.");
      updateSlot(slotIndex, { mediaId: "", mediaName: "", width: 0, height: 0, aspectRatio: 0 });
      setActiveSlot(slotIndex);
      setStatusForProject(targetProjectId, `Image supprimée · emplacement ${slotIndex + 1}`);
      return true;
    } catch (error) {
      setStatusForProject(targetProjectId, error instanceof Error ? error.message : "Suppression d’image impossible");
      return false;
    }
  }

  function toggleSlotSelection(index: number) {
    setSelectedSlots((current) => current.includes(index) ? current.filter((item) => item !== index) : [...current, index]);
  }

  function exitSelectMode() {
    setSelectMode(false);
    setSelectedSlots([]);
  }

  async function deleteSelectedSlotsMedia() {
    const targetProjectId = projectId;
    if (!targetProjectId) return setStatusMessage("Sélectionnez d’abord un projet Studio actif");
    const indices = [...selectedSlots].sort((a, b) => a - b).filter((index) => draft.slots[index]?.mediaId);
    if (!indices.length) return setStatusMessage("Aucune image remplie dans la sélection");
    if (!window.confirm(`Supprimer ${indices.length} image(s) sélectionnée(s) ? Cette action est définitive.`)) return;
    setBulkDeleting(true);
    let deleted = 0;
    for (const index of indices) {
      if (await deleteSlotMedia(index, { confirm: false })) deleted += 1;
    }
    setBulkDeleting(false);
    exitSelectMode();
    setStatusForProject(targetProjectId, `${deleted} image(s) supprimée(s) d’un coup`);
  }

  function exportManifest() {
    const manifest = templateVideoManifest(draft);
    downloadText(JSON.stringify(manifest, null, 2), `${draft.templateId}-${draft.durationSeconds}s-manifest.json`);
    const operation = createScopedToolRun(toolId, { projectId, draftId: linkedDraftId }, [draft.templateId, draft.title], { action: "export-template-manifest", durationSeconds: draft.durationSeconds, imageCount: preflight.imageCount });
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    setStatusMessage("Manifeste téléchargé · enregistrement dans les résultats en cours…");
    void createToolsArtifact({ projectId, toolId, kind: "json", name: `${draft.templateId}-${draft.durationSeconds}s-manifest.json`, mimeType: "application/json", data: manifest, metadata: { templateId: draft.templateId, imageMode: draft.imageMode, durationSeconds: draft.durationSeconds, imageCount: preflight.imageCount }, artifactId: `${operation.operationId}-manifest` }).unwrap().then((artifact) => {
      dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true }, updatedAt: new Date().toISOString() }));
      setStatusMessage("Manifeste exporté et enregistré dans les résultats · métadonnées locales uniquement");
    }).catch((cause) => {
      const message = `Manifeste téléchargé, mais non enregistré dans les résultats : ${failureMessage(cause, "échec de persistance")}`;
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { persisted: false }, updatedAt: new Date().toISOString() }));
      setStatusMessage(message);
    });
  }

  function exportAutomationRecipe() {
    const recipe = {
      version: 1,
      templateId: template.id,
      templateName: template.name,
      title: draft.title,
      format: draft.format,
      automation: template.automation,
      values: {
        text: draft.automationText,
        anchor: draft.automationAnchor,
        variant: draft.automationVariant,
      },
      sourceManifest: `${draft.templateId}-${draft.durationSeconds}s-manifest.json`,
      generatedAt: new Date().toISOString(),
    };
    const fileName = `${draft.templateId}-${draft.durationSeconds}s-automation.json`;
    downloadText(JSON.stringify(recipe, null, 2), fileName);
    const operation = createScopedToolRun(toolId, { projectId, draftId: linkedDraftId }, [draft.templateId, draft.title], { action: "export-automation-recipe", durationSeconds: draft.durationSeconds, imageCount: preflight.imageCount });
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    setStatusMessage("Recette téléchargée · enregistrement dans les résultats en cours…");
    void createToolsArtifact({ projectId, toolId, kind: "json", name: fileName, mimeType: "application/json", data: recipe, metadata: { templateId: template.id, automationMode: template.automation.mode, batchable: template.automation.batchable }, artifactId: `${operation.operationId}-automation` }).unwrap().then((artifact) => {
      dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true }, updatedAt: new Date().toISOString() }));
      setStatusMessage("Recette exportée et enregistrée · paramètres et sorties prêts pour une série");
    }).catch((cause) => {
      const message = `Recette téléchargée, mais non enregistrée dans les résultats : ${failureMessage(cause, "échec de persistance")}`;
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { persisted: false }, updatedAt: new Date().toISOString() }));
      setStatusMessage(message);
    });
  }

  async function startHyperFramesRender(quality: "preview" | "final") {
    if (!projectId) return setStatusMessage("Sélectionnez d’abord un projet Studio actif");
    if (!preflight.ready) return setStatusMessage(`Rendu bloqué · ${preflight.blockers[0]}`);
    const targetProjectId = projectId;
    const dimensions = motionTemplateDimensions(draft.format, quality === "preview" ? 0.5 : 1);
    const operation = createScopedToolRun(toolId, { projectId: targetProjectId, draftId: linkedDraftId }, [draft.templateId, draft.title], { action: "render-template-video", renderer: "hyperframes", quality, durationSeconds: draft.durationSeconds, imageCount: preflight.imageCount });
    hyperFramesOperationRef.current = operation;
    hyperFramesSettingsRef.current = { quality, imageCount: preflight.imageCount, templateId: template.id, imageMode: draft.imageMode, format: draft.format, durationSeconds: draft.durationSeconds, width: dimensions.width, height: dimensions.height };
    hyperFramesArtifactedIdRef.current = "";
    dispatch(toolRunUpserted({ ...operation, status: "running", proof: { phase: "Préparation de la composition", progress: 0 }, updatedAt: new Date().toISOString() }));
    setRendering(true);
    setHyperFramesRenderId("");
    setStatusMessage(`Préparation du rendu HyperFrames ${quality === "preview" ? "540p" : "1080p"} local…`);
    try {
      const render = await createHyperFramesRender({ projectId: targetProjectId, quality, draft }).unwrap();
      setHyperFramesRenderId(render.jobId);
      setStatusForProject(targetProjectId, `${render.phase} · composition HyperFrames en attente du bail de rendu`);
    } catch (error) {
      const message = error instanceof Error ? error.message : "Impossible de lancer le rendu HyperFrames.";
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { persisted: false }, updatedAt: new Date().toISOString() }));
      hyperFramesOperationRef.current = null;
      hyperFramesSettingsRef.current = null;
      setRendering(false);
      setStatusForProject(targetProjectId, message);
    }
  }

  async function renderMp4(quality: "preview" | "final") {
    return startHyperFramesRender(quality);
  }

  const currentSlot = draft.slots[activeSlot] || draft.slots[0];
  const previewDimensions = motionTemplateDimensions(draft.format);
  return <section className="motion-template-workspace motion-hyperframes-mode" aria-label="Gestionnaire de templates Motion HyperFrames" onPaste={(event) => void handlePaste(event)}>
    <div className="motion-template-tabs" role="tablist" aria-label="Espaces Motion">
      <button type="button" id="motion-tab-templates" role="tab" aria-controls="motion-panel-templates" aria-selected={activeTab === "templates"} className={activeTab === "templates" ? "active" : ""} onClick={() => onTabChange("templates")}>Templates vidéo <span>{MOTION_TEMPLATE_CATALOG.length}</span></button>
      <button type="button" id="motion-tab-editor" role="tab" aria-controls="motion-panel-editor" aria-selected={activeTab === "editor"} className={activeTab === "editor" ? "active" : ""} onClick={() => onTabChange("editor")}>Éditeur du template</button>
      <button type="button" id="motion-tab-advanced" role="tab" aria-controls="motion-panel-advanced" aria-selected={activeTab === "advanced"} className={activeTab === "advanced" ? "active" : ""} onClick={() => onTabChange("advanced")}>Motion avancé <span>53</span></button>
    </div>

    {activeTab === "templates" ? <div className="motion-template-manager" id="motion-panel-templates" role="tabpanel" aria-labelledby="motion-tab-templates" tabIndex={0}>
      <div className="motion-template-manager-head"><div><span className="motion-template-kicker">BIBLIOTHÈQUE LOCALE · HYPERFRAMES</span><h2>Choisissez une recette d’animation prête à remplir</h2><p>{MOTION_TEMPLATE_CATALOG.length} recettes compatibles 9:16 et 16:9 : les templates Motion classiques et les chaînes multi-outils sont séparés pour rendre leur différence visible. Les images, l’audio et le fond restent fournis manuellement.</p></div><div className="motion-template-manager-count">{visibleTemplates.length}<small>visibles</small></div></div>
      <div className="motion-template-filters"><label>Rechercher<input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Produit, récit, voyage…" /></label><label>Famille<select value={category} onChange={(event) => { const nextCategory = event.target.value; setCategory(nextCategory); if (nextCategory === "multi-tool-pipeline") setCatalogTab("specialized"); else if (nextCategory !== "all") setCatalogTab("motion"); }}><option value="all">Toutes les familles</option>{MOTION_TEMPLATE_CATEGORIES.map((item) => <option value={item.id} key={item.id}>{item.name}</option>)}</select></label></div>
      <div className="motion-template-catalog-tabs" role="tablist" aria-label="Type de production">
        <button type="button" id="motion-catalog-tab-specialized" role="tab" aria-selected={catalogTab === "specialized"} aria-controls="motion-catalog-panel-specialized" tabIndex={catalogTab === "specialized" ? 0 : -1} className={catalogTab === "specialized" ? "active specialized" : "specialized"} onClick={() => setCatalogTab("specialized")}><span className="motion-template-kicker">PRODUCTION SPÉCIALISÉE</span><strong>Chaînes multi-outils</strong><small>{pipelineTemplates.length} recettes · plusieurs outils coordonnés</small><b>{pipelineTemplates.length}</b></button>
        <button type="button" id="motion-catalog-tab-motion" role="tab" aria-selected={catalogTab === "motion"} aria-controls="motion-catalog-panel-motion" tabIndex={catalogTab === "motion" ? 0 : -1} className={catalogTab === "motion" ? "active" : ""} onClick={() => setCatalogTab("motion")}><span className="motion-template-kicker">ANIMATION MOTION</span><strong>Templates Motion classiques</strong><small>{standardTemplates.length} recettes · mise en page et mouvement</small><b>{standardTemplates.length}</b></button>
      </div>
      <div id="motion-catalog-panel-specialized" className="motion-template-catalog-panel" role="tabpanel" tabIndex={catalogTab === "specialized" ? 0 : -1} aria-labelledby="motion-catalog-tab-specialized" hidden={catalogTab !== "specialized"}>
        {pipelineTemplates.length ? <TemplateCollection title="Chaînes multi-outils" eyebrow="PRODUCTION SPÉCIALISÉE" description="Ces templates coordonnent plusieurs outils spécialisés et possèdent leur propre chaîne de production." templates={pipelineTemplates} selectedId={draft.templateId} onSelect={selectTemplate} /> : <p className="motion-template-empty">Aucun template ne correspond à cette recherche.</p>}
      </div>
      <div id="motion-catalog-panel-motion" className="motion-template-catalog-panel" role="tabpanel" tabIndex={catalogTab === "motion" ? 0 : -1} aria-labelledby="motion-catalog-tab-motion" hidden={catalogTab !== "motion"}>
        {standardTemplates.length ? <TemplateCollection title={category === "all" ? "Templates Motion classiques" : "Templates de la famille sélectionnée"} eyebrow={category === "all" ? "ANIMATION MOTION" : "FAMILLE FILTRÉE"} description={category === "all" ? `Recettes centrées sur la mise en page, le mouvement, la transition et l’effet HyperFrames.` : "Les recettes correspondant à la famille choisie."} templates={standardTemplates} selectedId={draft.templateId} onSelect={selectTemplate} /> : <p className="motion-template-empty">Aucun template ne correspond à cette recherche.</p>}
      </div>
    </div> : null}

    {activeTab === "editor" ? <div className={`motion-template-editor ${template.pipeline ? "has-pipeline" : ""}`} id="motion-panel-editor" role="tabpanel" aria-labelledby="motion-tab-editor" tabIndex={0}>
      {template.pipeline ? <TemplatePipeline pipeline={template.pipeline} /> : null}
      <header className="motion-template-editor-head"><div><span className="motion-template-kicker">ÉDITEUR · {template.categoryName}</span><h2>{template.name}</h2><p>{template.description} Mouvement : {motionTemplateMotionLabel(template.motion)} — {motionTemplateMotionProfileLabel(template.motionProfile)} · transition : {motionTemplateTransitionLabel(template.transition)} · effet : {motionTemplateEffectLabel(template.effect)}. Toutes les images sont choisies par vous.</p></div><button type="button" onClick={() => onTabChange("templates")}>Changer de template</button></header>
      <div className="motion-template-editor-controls"><label>Titre du projet<input value={draft.title} onChange={(event) => setDraft((current) => ({ ...current, title: event.target.value.slice(0, 160), updatedAt: new Date().toISOString() }))} /></label><label>Durée finale (secondes)<input type="number" min={MOTION_TEMPLATE_MIN_DURATION_SECONDS} max={MOTION_TEMPLATE_MAX_DURATION_SECONDS} step="1" value={draft.durationSeconds} onChange={(event) => updateDuration(event.target.value)} /><small>{draft.imageMode === "provided-images" ? `${preflight.imageCount} image(s) fournies · durée répartie` : `${expectedImageCount(draft.durationSeconds)} images · ${durationInFrames(draft.durationSeconds)} frames`} · 30 fps</small></label><label>Sous-titre optionnel<input value={draft.subtitle} onChange={(event) => setDraft((current) => ({ ...current, subtitle: event.target.value.slice(0, 600), updatedAt: new Date().toISOString() }))} /></label><label className="motion-template-check"><input type="checkbox" checked={draft.showSubtitles} onChange={(event) => setDraft((current) => ({ ...current, showSubtitles: event.target.checked, updatedAt: new Date().toISOString() }))} /> Afficher le sous-titre</label></div>
      {template.id === "audio-centered-cards" ? <fieldset className="motion-template-audio-mode"><legend>Audio de référence</legend><div className="motion-template-audio-control"><div><strong>{draft.voiceName || "Aucun audio fourni"}</strong><small>Le son est intégré au MP4. Les cartes suivent l’ordre des textes fournis.</small></div><label>Importer un audio<input type="file" accept="audio/mpeg,audio/wav,audio/ogg,audio/mp4,audio/x-m4a" onChange={(event) => { const file = event.target.files?.[0]; event.target.value = ""; if (file) void uploadAudio(file); }} /></label></div></fieldset> : null}
      <div className="motion-template-mode-row"><fieldset className="motion-template-format-mode"><legend>Format de sortie</legend><div className="motion-template-format-options">{MOTION_TEMPLATE_FORMATS.map((option) => <label className={`motion-template-format-option ${draft.format === option ? "active" : ""}`} key={option}><input type="radio" name="motion-template-format" checked={draft.format === option} onChange={() => updateFormat(option)} /><strong>{option}</strong><small>{motionTemplateDimensions(option).width} × {motionTemplateDimensions(option).height}</small></label>)}</div><p className="motion-template-format-note">Le même template conserve ses cartes centrées et recalcule la composition pour le vertical ou le paysage.</p></fieldset>
      <fieldset className="motion-template-background-mode"><legend>Arrière-plan</legend><div className="motion-template-background-options"><label className={`motion-template-background-option ${draft.backgroundMode === "image-series" ? "active" : ""}`}><input type="radio" name="motion-template-background" checked={draft.backgroundMode === "image-series"} onChange={() => updateBackgroundMode("image-series")} /><strong>Série d’images</strong><small>{draft.imageMode === "provided-images" ? "Vos images deviennent le fond de chaque carte." : "Le storyboard fournit les fonds successifs."}</small></label><label className={`motion-template-background-option ${draft.backgroundMode === "video" ? "active" : ""}`}><input type="radio" name="motion-template-background" checked={draft.backgroundMode === "video"} onChange={() => updateBackgroundMode("video")} /><strong>Vidéo de fond</strong><small>{draft.backgroundVideoName || "MP4 / WebM · proxy court recommandé · la vidéo boucle si nécessaire"}</small><input type="file" accept="video/mp4,video/webm" onChange={(event) => { const file = event.target.files?.[0]; event.target.value = ""; if (file) void uploadBackgroundVideo(file); }} /></label></div></fieldset>
      <fieldset className="motion-template-image-mode"><legend>Organisation des images</legend><div className="motion-template-image-mode-option"><input id="motion-image-mode-fixed" type="radio" name="motion-image-mode" checked={draft.imageMode === "fixed-cadence"} onChange={() => updateImageMode("fixed-cadence")} /><label htmlFor="motion-image-mode-fixed"><strong>Storyboard fixe</strong><small>Conserver le mode actuel : 2 images par seconde.</small></label></div><div className="motion-template-image-mode-option"><input id="motion-image-mode-provided" type="radio" name="motion-image-mode" checked={draft.imageMode === "provided-images"} onChange={() => updateImageMode("provided-images")} /><label htmlFor="motion-image-mode-provided"><strong>Images fournies</strong><small>Utiliser uniquement vos images et répartir la durée automatiquement.</small></label></div></fieldset></div>
      <section className="motion-template-automation" aria-label="Recette d’automatisation"><div className="motion-template-automation-head"><div><span className="motion-template-kicker">AUTOMATISATION · {automationLevelLabel(template.automation.level)}</span><h3>{template.automation.label}</h3><p>{template.automation.shortDescription} Déclencheur : {template.automation.trigger}.</p></div><span className={template.automation.batchable ? "motion-template-batch-badge" : "motion-template-batch-badge manual"}>{template.automation.batchable ? "Série prête" : "Guidé"}</span></div><div className="motion-template-automation-grid"><label>Mot ou libellé<input value={draft.automationText} onChange={(event) => updateAutomation({ automationText: event.target.value.slice(0, 180) })} placeholder="Ex. Le parcours réel" /></label><label>Point d’ancrage<input value={draft.automationAnchor} onChange={(event) => updateAutomation({ automationAnchor: event.target.value.slice(0, 180) })} placeholder="Ex. objet central, arête, miroir" /></label><label>Variante<input type="number" min="1" max="3" step="1" value={draft.automationVariant} onChange={(event) => updateAutomation({ automationVariant: Math.min(3, Math.max(1, Number(event.target.value) || 1)) })} /></label></div><div className="motion-template-automation-columns"><div><strong>Entrées</strong><ul>{template.automation.inputs.map((item) => <li key={item}>{item}</li>)}</ul></div><div><strong>Sorties automatiques</strong><ul>{template.automation.outputs.map((item) => <li key={item}>{item}</li>)}</ul></div><div><strong>Paramètres</strong><ul>{template.automation.parameters.map((item) => <li key={item}>{item}</li>)}</ul></div></div></section>
      <div className="motion-template-dropzone" onDragOver={(event) => { event.preventDefault(); setDragging(true); }} onDragLeave={() => setDragging(false)} onDrop={(event) => void handleDrop(event)} data-dragging={dragging}><strong>Déposez vos images ici</strong><span>{draft.imageMode === "provided-images" ? `${preflight.imageCount} image(s) fournie(s) · aucune quantité imposée` : `Import multiple automatique dans l’ordre chronologique · ${preflight.imageCount}/${preflight.expectedImageCount}`}</span><label>Importer plusieurs images<input type="file" accept="image/png,image/jpeg,image/webp" multiple onChange={(event) => void importImages(event)} /></label></div>
       <div className="motion-template-editor-grid"><div className="motion-template-slots"><div className="motion-template-slots-head"><strong>Storyboard manuel</strong><small>{draft.imageMode === "provided-images" ? "Une carte par image fournie · durée répartie" : "Chaque emplacement = 0,5 seconde"} · Sélectionnez une carte puis collez avec Ctrl+V</small></div>{selectMode ? <div className="motion-template-select-bar" role="toolbar" aria-label="Suppression multiple"><strong>{selectedSlots.length} sélectionnée(s)</strong><span>Cliquez les cartes remplies pour cocher</span><button type="button" disabled={!selectedSlots.some((index) => draft.slots[index]?.mediaId) || bulkDeleting} onClick={() => void deleteSelectedSlotsMedia()}>{bulkDeleting ? "Suppression…" : `Supprimer (${selectedSlots.filter((index) => draft.slots[index]?.mediaId).length})`}</button><button type="button" onClick={exitSelectMode}>Annuler</button></div> : null}<div className={`motion-template-slot-grid ${selectMode ? "select-mode" : ""}`}>{visibleSlotEntries.map(({ slot, index }, displayIndex) => {
            const slotMediaUrl = slot.mediaId ? mediaUrl(slot.mediaId, projectId) : "";
            const isSelected = selectedSlots.includes(index);
            const slotCardClass = `motion-template-slot ${index === activeSlot && !selectMode ? "active" : ""} ${slot.mediaId ? "filled" : ""} ${selectMode && slot.mediaId ? "selectable" : ""} ${isSelected ? "selected" : ""}`;
            return <article className={slotCardClass} key={slot.id}>
              <button type="button" className="motion-template-slot-select" aria-pressed={selectMode && slot.mediaId ? isSelected : undefined} aria-label={selectMode && slot.mediaId ? `${isSelected ? "Désélectionner" : "Sélectionner pour suppression"} l’emplacement ${displayIndex + 1}, ${slot.role}` : `Sélectionner l’emplacement ${displayIndex + 1}, ${slot.role}${index === activeSlot ? ", sélectionné" : ""}`} onClick={() => (selectMode && slot.mediaId ? toggleSlotSelection(index) : setActiveSlot(index))}>
                <div className="motion-template-slot-top"><b>{String(displayIndex + 1).padStart(3, "0")}</b><span>{slot.role}</span></div>
                {slot.mediaId ? <SlotImage src={slotMediaUrl} alt={`${index + 1} · ${slot.role}`} /> : <div className="motion-template-slot-placeholder">+</div>}
                {selectMode && slot.mediaId ? <span className="motion-template-slot-check" aria-hidden="true">✓</span> : null}
              </button>
               <div className="motion-template-slot-actions"><label title="Remplacer l’image"><ImagePlus aria-hidden="true" size={13} strokeWidth={1.9} /><span className="motion-template-sr-only">Remplacer</span><input type="file" accept="image/png,image/jpeg,image/webp" onChange={(event) => void importImages(event, index)} /></label><button type="button" title="Coller une image depuis le presse-papiers" onClick={() => void pasteFromClipboard(index)} aria-label={`Coller une image dans l’emplacement ${displayIndex + 1}`}><SquarePen aria-hidden="true" size={13} strokeWidth={1.9} /><span className="motion-template-sr-only">Coller</span></button>{slot.mediaId ? <a href={mediaDownloadUrl(slot.mediaId, projectId)} download={slot.mediaName} title={`Télécharger ${slot.mediaName || "l’image"}`} aria-label={`Télécharger l’image de l’emplacement ${displayIndex + 1}`}><Download aria-hidden="true" size={13} strokeWidth={1.9} /><span className="motion-template-sr-only">Télécharger</span></a> : null}{slot.mediaId ? <button type="button" className="danger" title={selectMode ? "Terminer la sélection multiple" : "Supprimer plusieurs images d’un coup"} onClick={() => (selectMode ? exitSelectMode() : (setSelectMode(true), setSelectedSlots([])))} aria-label={selectMode ? `Terminer la sélection multiple (emplacement ${displayIndex + 1})` : `Supprimer plusieurs images d’un coup (emplacement ${displayIndex + 1})`}><Trash2 aria-hidden="true" size={13} strokeWidth={1.9} /><span className="motion-template-sr-only">Supprimer</span></button> : null}</div>
              <small>{slot.mediaName || "Image manuelle à fournir"}</small>
            </article>;
      })}</div></div><aside className="motion-template-preview"><MotionHyperFramesPreview draft={draft} template={template} mediaBaseUrl={projectMediaBaseUrl} width={previewDimensions.width} height={previewDimensions.height} /><p className="motion-template-preview-note" role="status">Aperçu HyperFrames seekable : {preflight.imageCount ? "vos médias et les animations HTML/GSAP du template" : "structure animée avec placeholders, mise en page et effet du template"}.</p><div className="motion-template-preflight"><div><strong>Contrôle qualité</strong><span className={preflight.ready && !preflight.warnings.length ? "ok" : "warning"}>{preflight.ready ? (preflight.warnings.length ? "Prêt · vérifier" : "Prêt") : "À compléter"}</span></div><p>{draft.imageMode === "provided-images" ? `${preflight.imageCount} image(s) fournie(s) · durée répartie · ${draft.durationSeconds} s` : `${preflight.imageCount}/${preflight.expectedImageCount} images · ${draft.durationSeconds} s`} · {previewDimensions.width}×{previewDimensions.height} final</p>{preflight.warnings.slice(0, 3).map((warning) => <small key={warning}>• {warning}</small>)}</div></aside></div>
      <div className="motion-template-slot-inspector"><strong>Emplacement {String(activeSlot + 1).padStart(3, "0")} · {currentSlot?.role}</strong>{currentSlot ? <input aria-label="Légende de l’image" placeholder="Légende facultative" value={currentSlot.caption} onChange={(event) => updateSlot(activeSlot, { caption: event.target.value.slice(0, 240) })} /> : null}</div>
      <footer className="motion-template-footer"><span role="status">{status}</span><div><button type="button" onClick={exportManifest}>Exporter le manifeste</button><button type="button" onClick={exportAutomationRecipe}>Exporter la recette auto</button><button type="button" onClick={() => void renderMp4("preview")} disabled={rendering || !preflight.ready}>Aperçu HyperFrames 540p</button><button type="button" className="primary" onClick={() => void renderMp4("final")} disabled={rendering || !preflight.ready}>{rendering ? "Rendu…" : `Rendre MP4 HyperFrames 1080p`}</button></div></footer>
    </div> : null}

    {activeTab === "advanced" ? <div className="motion-template-advanced-note" id="motion-panel-advanced" role="tabpanel" aria-labelledby="motion-tab-advanced" tabIndex={0}><strong>Motion avancé est séparé</strong><p>Vous y trouverez les 53 animations unitaires et le montage. Cet espace ne partage ni les slots d’images ni la durée du template sélectionné.</p><button type="button" onClick={() => onTabChange("templates")}>Retourner aux templates</button></div> : null}
  </section>;
}

const LAYOUT_TEXT: Record<MotionTemplateDefinition["layout"], string> = {
  "full-bleed": "Plein écran",
  "detail-pair": "Hero + détails",
  "collage-three": "Mosaïque",
  "split-compare": "Split",
  filmstrip: "Bande film",
  "annotated-card": "Carte annotée",
  timeline: "Chronologie",
  "proof-stats": "Preuve chiffrée",
  "reveal-cta": "Révélation",
};
