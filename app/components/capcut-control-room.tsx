"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { createToolRun } from "../domain/tools-workspace";
import { useCreateToolsArtifactMutation } from "../store/api";
import { StudioContextBarSurface } from "./studio-context-bar";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import { capcutTemplatesChanged, type CapCutTransitionTemplate } from "../store/preferences-slice";

const API_ROOT = "/api/capcut";

type Transition = {
  id: string;
  name: string;
  category: string;
  duration: number;
  path: string;
  resourceId: string;
  local: boolean;
  overlap: boolean;
  occurrences: number;
  boundaries: number[];
  tracks: number[];
};

type AvailableTransition = { slug: string; name: string; category: string };
type TransitionTemplate = CapCutTransitionTemplate;

type Cut = {
  number: number;
  atSeconds: number;
  transitions: Array<Transition | null>;
  tracks: Array<{ trackIndex: number; leftDuration: number; rightDuration: number; atSeconds: number; transitionRef: string }>;
};

type Audit = {
  projectPath: string;
  name: string;
  duration: number;
  fps: number;
  trackCount: number;
  videoTrackCount: number;
  tracks: Array<{ trackIndex: number; name: string; segmentCount: number; cutCount: number; transitionCount: number; coveredCuts: number; missingCuts: number[]; coveragePercent: number }>;
  segmentCountPerVideoTrack: number | null;
  cutCount: number;
  aligned: boolean;
  cuts: Cut[];
  transitions: Transition[];
  transitionRefCount: number;
  transitionMaterialCount: number;
  availableTransitions: AvailableTransition[];
  categoryCounts: Record<string, number>;
  timelineFiles: string[];
  timelineHashes: string[];
  mirrorsInSync: boolean;
  cache: { root: string; packageCount: number; detectedLocally: number };
  capcut: { open: boolean; processes: string[]; detectable: boolean };
  suggestions: Suggestion[];
  guardrails: Array<{ key: string; label: string; passed: boolean }>;
};

type Suggestion = {
  id: string;
  name: string;
  tone: string;
  description: string;
  fit: number;
  recipe: string;
  recommendation: string;
  cutCount: number;
  basedOn: number;
};

type Project = { projectPath: string; name: string; draftId?: string; duration?: number; auditError?: string };
type HistoryEntry = { id?: string; operationId?: string; type: string; status: string; at: string; backup?: string; before?: AuditSummary; after?: AuditSummary };
type AuditSummary = { videoTrackCount: number; segmentCountPerVideoTrack: number | null; cutCount: number; transitionRefCount: number; transitionMaterialCount: number; coveragePercent: number; mirrorsInSync: boolean };
type TransitionRemovalResult = { removed_transition_reference_count?: number; removed_transition_material_count?: number };

type ApiEnvelope = { audit: Audit; history: HistoryEntry[] };

async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`${API_ROOT}${path}`, { ...init, cache: "no-store", headers: { "Content-Type": "application/json", ...(init?.headers || {}) } });
  const payload = await response.json().catch(() => null) as { error?: unknown } | null;
  if (!response.ok) throw new Error(String(payload?.error || `Le moteur local a répondu ${response.status}.`));
  return payload as T;
}

function formatDuration(value: number) {
  const total = Math.max(0, Math.round(value || 0));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

function formatTime(value: number) {
  const totalTenths = Math.max(0, Math.round((Number(value) || 0) * 10));
  const minutes = Math.floor(totalTenths / 600);
  const remainingTenths = totalTenths % 600;
  return `${minutes}:${String(Math.floor(remainingTenths / 10)).padStart(2, "0")}.${remainingTenths % 10}`;
}

function formatInspectorTime(value: number) {
  const totalHundredths = Math.max(0, Math.round((Number(value) || 0) * 100));
  const minutes = Math.floor(totalHundredths / 6000);
  const seconds = Math.floor((totalHundredths % 6000) / 100);
  const hundredths = totalHundredths % 100;
  return `${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}.${String(hundredths).padStart(2, "0")}`;
}

function applyBlockReason(audit: Audit | null, busy: string) {
  if (busy) return "Contrôle en cours…";
  if (!audit) return "Audit requis";
  if (!audit.capcut.detectable) return "Détection CapCut indisponible";
  if (audit.capcut.open) return "Fermer CapCut d’abord";
  if (!audit.mirrorsInSync) return "Miroirs désynchronisés";
  if (!audit.aligned) return "Pistes non alignées";
  if (audit.videoTrackCount !== 2) return "Deux pistes vidéo requises";
  if (!audit.cutCount) return "Aucun raccord détecté";
  return `${audit.cutCount} raccords × ${audit.videoTrackCount} pistes = ${audit.cutCount * audit.videoTrackCount} références attendues`;
}

function categoryClass(category: string) {
  return `cch-chip cch-chip-${category.toLowerCase().replaceAll(" ", "-").replaceAll("é", "e")}`;
}

function categoryGlyph(category: string) {
  if (category === "3D") return "◇";
  if (category === "Flou") return "◌";
  if (category === "Glitch") return "⌁";
  if (category === "Flash" || category === "Lumière") return "✦";
  return "↗";
}

function CutPreviewImage({ src, label }: { src: string; label: string }) {
  const [failedSrc, setFailedSrc] = useState("");
  const failed = failedSrc === src;
  if (failed) return <div className="cch-plan-thumbnail is-fallback"><span aria-label={`${label} indisponible`}>Aperçu<br />indisponible</span></div>;
  return <div className="cch-plan-thumbnail">
    {/* eslint-disable-next-line @next/next/no-img-element -- local FFmpeg frame, intentionally not proxied through an image optimizer */}
    <img src={src} alt={label} onError={() => setFailedSrc(src)} />
  </div>;
}

export default function CapCutControlRoom({ embedded = false, projectId = "", linkedDraftId = "" }: { embedded?: boolean; projectId?: string; linkedDraftId?: string } = {}) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const customTemplates = useAppSelector((state) => state.preferences.capcutTemplates);
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectPath, setProjectPath] = useState("");
  const [audit, setAudit] = useState<Audit | null>(null);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [selectedTemplate, setSelectedTemplate] = useState("viral-clean");
  const [selectedTransitionSlug, setSelectedTransitionSlug] = useState("fondu-panneau");
  const [customTemplateName, setCustomTemplateName] = useState("");
  const [customTemplateSteps, setCustomTemplateSteps] = useState<string[]>(["fondu-panneau"]);
  const [editingTemplateId, setEditingTemplateId] = useState("");
  const [cutNotes, setCutNotes] = useState<Record<number, string>>({});
  const [selectedCut, setSelectedCut] = useState(1);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [dangerArmed, setDangerArmed] = useState(false);
  const [busy, setBusy] = useState<"loading" | "applying" | "removing" | "restoring" | "" >("loading");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [noticeSeverity, setNoticeSeverity] = useState<"success" | "warning">("success");
  const auditRequestId = useRef(0);

  const loadProjects = useCallback(async () => {
    setBusy("loading");
    setError("");
    setAudit(null);
    setHistory([]);
    setNotice("");
    setDangerArmed(false);
    try {
      const result = await requestJson<{ projects: Project[]; defaultProject: string }>("/control/projects");
      const nextProjects = result.projects || [];
      setProjects(nextProjects);
      const linkedProject = linkedDraftId ? nextProjects.find((project) => project.draftId === linkedDraftId) : undefined;
      setProjectPath((current) => linkedDraftId
        ? linkedProject?.projectPath || ""
        : current && nextProjects.some((project) => project.projectPath === current) ? current : "");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Le service local CapCut est indisponible.");
    } finally {
      setBusy("");
    }
  }, [linkedDraftId]);

  const persistAuditArtifact = useCallback(async (
    operation: ReturnType<typeof createToolRun>,
    nextAudit: Audit,
    action: string,
  ): Promise<boolean> => {
    try {
      const artifact = await createToolsArtifact({
        projectId,
        toolId: "capcut",
        name: `${nextAudit.name || "brouillon-capcut"}-${action}.json`,
        kind: "report",
        mimeType: "application/json",
        data: nextAudit,
        metadata: { action, draftId: linkedDraftId || "", cutCount: nextAudit.cutCount, transitionCount: nextAudit.transitionRefCount },
        artifactId: operation.operationId + "-result",
      }).unwrap();
      dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { cutCount: nextAudit.cutCount, persisted: true }, updatedAt: new Date().toISOString() }));
      return true;
    } catch {
      dispatch(toolRunUpserted({ ...operation, status: "completed", proof: { cutCount: nextAudit.cutCount, persisted: false }, nextAction: "Télécharger ou conserver l’audit affiché avant de fermer.", updatedAt: new Date().toISOString() }));
      return false;
    }
  }, [createToolsArtifact, dispatch, linkedDraftId, projectId]);

  const loadAudit = useCallback(async (pathValue = projectPath) => {
    if (!pathValue) return;
    const requestId = auditRequestId.current + 1;
    auditRequestId.current = requestId;
    setBusy("loading");
    setError("");
    setNotice("");
    setAudit(null);
    setHistory([]);
    const operation = createScopedToolRun(
      "capcut",
      { projectId, draftId: linkedDraftId },
      [pathValue],
      { action: "audit" },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const result = await requestJson<ApiEnvelope>(`/control/audit?projectPath=${encodeURIComponent(pathValue)}`);
      if (requestId !== auditRequestId.current) return;
      setAudit(result.audit);
      setHistory(result.history || []);
      setSelectedTransitionSlug((current) => result.audit.availableTransitions.some((transition) => transition.slug === current)
        ? current
        : result.audit.availableTransitions[0]?.slug || "");
      setCustomTemplateSteps((current) => current.map((slug) => result.audit.availableTransitions.some((transition) => transition.slug === slug)
        ? slug
        : result.audit.availableTransitions[0]?.slug || "").filter(Boolean));
      setSelectedCut((current) => Math.min(Math.max(1, current), result.audit.cutCount || 1));
      const artifactSaved = await persistAuditArtifact(operation, result.audit, "audit");
      if (!artifactSaved && requestId === auditRequestId.current) {
        setNotice("L’audit reste affiché, mais son rapport n’a pas été enregistré. Télécharge-le ou conserve-le avant de fermer.");
        setNoticeSeverity("warning");
      }
    } catch (cause) {
      if (requestId !== auditRequestId.current) return;
      setError(cause instanceof Error ? cause.message : "L’audit CapCut a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: cause instanceof Error ? cause.message : "L’audit CapCut a échoué.", updatedAt: new Date().toISOString() }));
    } finally {
      if (requestId === auditRequestId.current) setBusy("");
    }
  }, [createScopedToolRun, dispatch, linkedDraftId, persistAuditArtifact, projectId, projectPath]);

  useEffect(() => {
    const timer = window.setTimeout(() => void loadProjects(), 0);
    return () => window.clearTimeout(timer);
  }, [loadProjects]);
  useEffect(() => {
    if (!projectPath) return;
    const timer = window.setTimeout(() => void loadAudit(projectPath), 0);
    return () => window.clearTimeout(timer);
  }, [loadAudit, projectPath]);
  const selectedCutData = audit?.cuts.find((cut) => cut.number === selectedCut) || audit?.cuts[0] || null;
  const selectedSuggestion = audit?.suggestions.find((suggestion) => suggestion.id === selectedTemplate) || audit?.suggestions[0] || null;
  const selectedTransition = audit?.availableTransitions.find((transition) => transition.slug === selectedTransitionSlug);
  const latestBackup = history.find((entry) => (entry.type === "transitions-apply" || entry.type === "transitions-remove-all") && entry.backup)?.backup || "";
  const coverage = audit?.tracks.length ? Math.min(...audit.tracks.map((track) => track.coveragePercent)) : 0;
  const transitionFree = Boolean(audit && audit.transitionRefCount === 0 && audit.transitionMaterialCount === 0 && audit.tracks.every((track) => track.transitionCount === 0));
  const canWrite = Boolean(audit && !busy && audit.capcut.detectable && !audit.capcut.open && audit.mirrorsInSync && audit.aligned && audit.videoTrackCount === 2 && audit.cutCount > 0);
  const canApply = Boolean(canWrite && selectedTransition);
  const canRemoveAll = Boolean(audit && !busy && audit.capcut.detectable && !audit.capcut.open && audit.mirrorsInSync && audit.transitionRefCount > 0);
  const linkedProjectMissing = Boolean(linkedDraftId && projects.length && !projects.some((project) => project.draftId === linkedDraftId));
  const selectedCutTransitions = (selectedCutData?.transitions || []).filter((transition): transition is Transition => Boolean(transition));
  const selectedCutType = selectedCutTransitions.length ? selectedCutTransitions.map((transition) => transition.name).join(" · ") : "Coupe franche";
  const selectedCutConfidence = audit?.mirrorsInSync && audit.aligned ? "Élevée" : audit?.mirrorsInSync ? "À vérifier" : "Non vérifiée";
  const selectedCutNote = selectedCutData ? cutNotes[selectedCutData.number] || "" : "";
  const selectedCutTransitionDuration = selectedCutTransitions.length ? Math.max(...selectedCutTransitions.map((transition) => transition.duration)) : 0;
  const selectedCutOverlaps = selectedCutTransitions.length > 0 && selectedCutTransitions.every((transition) => transition.overlap);
  const selectedCutPreviewTrack = selectedCutData?.tracks
    .filter((track) => track.leftDuration > 0 && track.rightDuration > 0)
    .sort((left, right) => right.leftDuration + right.rightDuration - (left.leftDuration + left.rightDuration))[0]
    || selectedCutData?.tracks.find((track) => track.leftDuration > 0 || track.rightDuration > 0)
    || null;
  const selectedCutTrackLabel = selectedCutData?.tracks
    .filter((track) => track.leftDuration > 0 && track.rightDuration > 0)
    .map((track) => track.trackIndex + 1)
    .join(" et ") || "—";
  const selectedCutPreviewPosition = selectedCutPreviewTrack?.atSeconds || selectedCutData?.atSeconds || 0;
  const cutPreviewUrl = (side: "before" | "after") => selectedCutData && projectPath
    ? `${API_ROOT}/control/preview?projectPath=${encodeURIComponent(projectPath)}&cut=${selectedCutData.number}&side=${side}${selectedCutPreviewTrack ? `&trackIndex=${selectedCutPreviewTrack.trackIndex}` : ""}`
        : "";

  function chooseProjectPath(nextPath: string) {
    const nextProject = projects.find((project) => project.projectPath === nextPath);
    if (linkedDraftId && nextProject?.draftId !== linkedDraftId) {
      setError("Le dossier vidéo actif est lié à un autre brouillon CapCut. Change explicitement de dossier avant de choisir cette cible.");
      return;
    }
    setError("");
    setProjectPath(nextPath);
  }
  const categoryRows = useMemo(() => Object.entries(audit?.categoryCounts || {}).sort((a, b) => b[1] - a[1]), [audit]);

  const applyTransitionPlan = async (label: string, selection: { transitionSlug?: string; transitionSequence?: string[] }) => {
    if (!audit || !canWrite) return;
    const confirmed = window.confirm(`Appliquer ${label} aux ${audit.cutCount} raccords détectés sur ${audit.videoTrackCount} piste(s) vidéo ? Un backup sera créé avant l’écriture.`);
    if (!confirmed) return;
    setBusy("applying");
    setError("");
    setNotice("");
    const operation = createScopedToolRun(
      "capcut",
      { projectId, draftId: linkedDraftId },
      [projectPath, selectedTransitionSlug],
      { action: "apply-transitions", selection: JSON.stringify(selection) },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const result = await requestJson<ApiEnvelope & { historyEntry?: HistoryEntry }>("/control/transitions/apply", { method: "POST", body: JSON.stringify({ projectPath, confirm: true, ...selection }) });
      setAudit(result.audit);
      setHistory(result.history || []);
      const artifactSaved = await persistAuditArtifact(operation, result.audit, "transitions-apply");
      setNotice(artifactSaved
        ? `${label} appliqué et vérifié : ${result.audit.transitionRefCount} références de transitions. Backup créé automatiquement.`
        : `${label} appliqué et vérifié; le backup est créé, mais le rapport n’a pas été enregistré. Télécharge-le ou conserve-le avant de fermer.`);
      setNoticeSeverity(artifactSaved ? "success" : "warning");
      setDangerArmed(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "L’écriture CapCut a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: cause instanceof Error ? cause.message : "L’écriture CapCut a échoué.", updatedAt: new Date().toISOString() }));
    } finally {
      setBusy("");
    }
  };

  const applyTransitions = async () => {
    if (!canApply || !selectedTransition) return;
    await applyTransitionPlan(`« ${selectedTransition.name} »`, { transitionSlug: selectedTransitionSlug });
  };

  const restoreTransitions = async () => {
    if (!latestBackup) return;
    const confirmed = window.confirm("Restaurer la dernière sauvegarde CapCut ? Cela annulera la dernière opération de transitions.");
    if (!confirmed) return;
    setBusy("restoring");
    setError("");
    setNotice("");
    const operation = createScopedToolRun(
      "capcut",
      { projectId, draftId: linkedDraftId },
      [projectPath, latestBackup],
      { action: "restore-transitions" },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const result = await requestJson<ApiEnvelope>("/control/transitions/restore", { method: "POST", body: JSON.stringify({ projectPath, backup: latestBackup, confirm: true }) });
      setAudit(result.audit);
      setHistory(result.history || []);
      const artifactSaved = await persistAuditArtifact(operation, result.audit, "transitions-restore");
      setNotice(artifactSaved
        ? "Sauvegarde restaurée et vérifiée."
        : "Sauvegarde restaurée et vérifiée; le rapport n’a pas été enregistré. Télécharge-le ou conserve-le avant de fermer.");
      setNoticeSeverity(artifactSaved ? "success" : "warning");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "La restauration CapCut a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: cause instanceof Error ? cause.message : "La restauration CapCut a échoué.", updatedAt: new Date().toISOString() }));
    } finally {
      setBusy("");
    }
  };

  const removeAllTransitions = async () => {
    if (!canRemoveAll || !audit) return;
    const confirmed = window.confirm(`Retirer les ${audit.transitionRefCount} références de transitions du brouillon ? Les pistes, segments et raccords seront conservés sans transition. Une sauvegarde complète sera créée avant l’écriture.`);
    if (!confirmed) return;
    setBusy("removing");
    setError("");
    setNotice("");
    const operation = createScopedToolRun(
      "capcut",
      { projectId, draftId: linkedDraftId },
      [projectPath],
      { action: "remove-transitions" },
    );
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    try {
      const result = await requestJson<ApiEnvelope & { historyEntry?: HistoryEntry; result?: TransitionRemovalResult }>("/control/transitions/remove-all", { method: "POST", body: JSON.stringify({ projectPath, confirm: true }) });
      setAudit(result.audit);
      setHistory(result.history || []);
      const artifactSaved = await persistAuditArtifact(operation, result.audit, "transitions-remove-all");
      const removedReferences = result.result?.removed_transition_reference_count ?? 0;
      const removedMaterials = result.result?.removed_transition_material_count ?? 0;
      const dryCuts = result.audit.cutCount;
      setNotice(artifactSaved
        ? `Mode sans transition vérifié : ${removedReferences} références et ${removedMaterials} matériaux supprimés, ${result.audit.videoTrackCount} piste(s) et ${result.audit.segmentCountPerVideoTrack ?? "les"} segment(s) conservés, ${dryCuts} raccord(s) sec(s). Backup créé automatiquement.`
        : `Mode sans transition vérifié : ${removedReferences} références et ${removedMaterials} matériaux supprimés, ${result.audit.videoTrackCount} piste(s) et ${result.audit.segmentCountPerVideoTrack ?? "les"} segment(s) conservés, ${dryCuts} raccord(s) sec(s). Backup créé, mais le rapport n’a pas été enregistré; télécharge-le ou conserve-le avant de fermer.`);
      setNoticeSeverity(artifactSaved ? "success" : "warning");
      setDangerArmed(false);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Le retrait des transitions CapCut a échoué.");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: cause instanceof Error ? cause.message : "Le retrait des transitions CapCut a échoué.", updatedAt: new Date().toISOString() }));
    } finally {
      setBusy("");
    }
  };

  const transitionName = (slug: string) => audit?.availableTransitions.find((transition) => transition.slug === slug)?.name || slug;

  const addCustomTemplateStep = () => {
    if (customTemplateSteps.length >= 24 || !audit?.availableTransitions.length) return;
    setCustomTemplateSteps((current) => [...current, selectedTransitionSlug || audit.availableTransitions[0].slug]);
  };

  const removeCustomTemplateStep = (index: number) => {
    if (customTemplateSteps.length <= 1) return;
    setCustomTemplateSteps((current) => current.filter((_, stepIndex) => stepIndex !== index));
  };

  const saveCustomTemplate = () => {
    const steps = customTemplateSteps.filter((slug) => audit?.availableTransitions.some((transition) => transition.slug === slug));
    if (!steps.length) {
      setError("Ajoute au moins une transition à ton template.");
      return;
    }
    const name = customTemplateName.trim() || `Template ${customTemplates.length + 1}`;
    const id = editingTemplateId || `custom-template-${Date.now()}`;
    const template = { id, name, steps };
    const nextTemplates = customTemplates.some((item) => item.id === id)
      ? customTemplates.map((item) => item.id === id ? template : item)
      : [...customTemplates, template];
    dispatch(capcutTemplatesChanged(nextTemplates));
    setEditingTemplateId(id);
    setCustomTemplateName(name);
    setNotice(`Template « ${name} » enregistré localement.`);
    setNoticeSeverity("success");
  };

  const editCustomTemplate = (template: TransitionTemplate) => {
    setEditingTemplateId(template.id);
    setCustomTemplateName(template.name);
    setCustomTemplateSteps(template.steps);
  };

  const deleteCustomTemplate = (template: TransitionTemplate) => {
    if (!window.confirm(`Supprimer le template « ${template.name} » ? Cette action retire uniquement ce template local et ne modifie pas le brouillon CapCut.`)) return;
    dispatch(capcutTemplatesChanged(customTemplates.filter((item) => item.id !== template.id)));
    if (editingTemplateId === template.id) {
      setEditingTemplateId("");
      setCustomTemplateName("");
      setCustomTemplateSteps([selectedTransitionSlug || audit?.availableTransitions[0]?.slug || "fondu-panneau"]);
    }
  };

  const startNewCustomTemplate = () => {
    setEditingTemplateId("");
    setCustomTemplateName("");
    setCustomTemplateSteps([selectedTransitionSlug || audit?.availableTransitions[0]?.slug || "fondu-panneau"]);
    setError("");
    setNotice("");
  };

  const applyCustomTemplate = async (template: TransitionTemplate) => {
    if (!canWrite || !template.steps.length) return;
    await applyTransitionPlan(`le template « ${template.name} »`, { transitionSequence: template.steps });
  };

  const historyLabel = (type: string) => type.includes("restore") ? "Restauration" : type.includes("remove-all") ? "Transitions retirées" : "Transitions appliquées";

  const focusPanel = (id: string) => {
    document.getElementById(id)?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  return <div className={`cch-room ${embedded ? "cch-embedded" : ""}`}>
    {embedded ? <StudioContextBarSurface surface="tool:capcut">
      <span className="studio-contextbar-label"><small>PROJET CAPCUT</small><strong>{audit?.name || "Transitions CapCut"}</strong></span>
      {linkedDraftId ? <span className="studio-contextbar-select studio-contextbar-grow cch-linked-project-target" aria-label="Projet CapCut lié au Studio actif" title={linkedDraftId}>{audit?.name || linkedDraftId}</span> : <select className="studio-contextbar-select studio-contextbar-grow" aria-label="Brouillon CapCut actif" value={projectPath} onChange={(event) => chooseProjectPath(event.currentTarget.value)} disabled={!projects.length || busy !== ""}><option value="" disabled>Choisir un brouillon CapCut</option>{projects.map((project) => <option key={project.projectPath} value={project.projectPath}>{project.name}</option>)}</select>}
      <button type="button" className="studio-contextbar-icon" aria-label="Actualiser l’audit" onClick={() => void loadAudit()} disabled={!projectPath || busy !== ""}>↻</button>
      <span className="studio-contextbar-chip">{audit ? `${audit.cutCount} raccords` : "Audit en attente"}</span>
      {audit && !audit.aligned ? <span className="studio-contextbar-chip studio-contextbar-chip-warning">! Pistes non alignées</span> : null}
      <span className="studio-contextbar-spacer" />
      <div className="studio-contextbar-blocker"><button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => void applyTransitions()} disabled={!canApply}>{busy === "applying" ? "Écriture…" : "Appliquer"}</button>{!canApply && audit ? <small>{applyBlockReason(audit, busy)}</small> : null}</div>
      <details className="studio-contextbar-menu">
        <summary className="studio-contextbar-action studio-contextbar-danger" aria-label="Actions de retrait">Retirer <span aria-hidden="true">⌄</span></summary>
        <div className="studio-contextbar-menu-panel"><button type="button" className="studio-contextbar-menu-action studio-contextbar-danger" onClick={() => void removeAllTransitions()} disabled={!canRemoveAll}>{transitionFree ? "Déjà sans transition" : "Retirer les transitions"}</button></div>
      </details>
    </StudioContextBarSurface> : null}
    <section className="cch-dashboard-head">
      <div className="cch-dashboard-title">
        <div className="cch-dashboard-breadcrumb"><span>OUTILS</span><b>/</b><strong>TRANSITIONS CAPCUT</strong></div>
        <p className="ccs-eyebrow">TRANSITIONS CAPCUT / LOCAL</p>
        <h1>Analyser les transitions<br /><em>avec preuve.</em></h1>
        <p className="cch-hero-copy">Inspecte les raccords réellement présents, choisis un rythme cohérent et n’écris dans CapCut qu’après validation des garde-fous.</p>
      </div>
      <div className="cch-project-card">
        <div><span className="cch-kicker">BROUILLON CAPCUT AUDITÉ</span><strong title={audit?.name || "Détection en cours"}>{audit?.name || "Détection en cours"}</strong><small>{audit ? `${formatDuration(audit.duration)} · ${audit.fps} fps · ${audit.videoTrackCount} piste${audit.videoTrackCount === 1 ? "" : "s"} vidéo` : "Le service local cherche les projets disponibles."}</small></div>
      <div className="cch-project-actions"><select aria-label="Brouillon CapCut" value={projectPath} onChange={(event) => chooseProjectPath(event.currentTarget.value)} disabled={!projects.length || busy !== ""}><option value="" disabled>Choisir un brouillon CapCut</option>{projects.map((project) => <option key={project.projectPath} value={project.projectPath}>{project.name}</option>)}</select><button className="cch-button subtle" type="button" onClick={() => void loadAudit()} disabled={!projectPath || busy !== ""}>↻ Actualiser</button></div>
      </div>
    </section>

    {linkedProjectMissing ? <div className="cch-alert error" role="alert"><strong>Cible CapCut introuvable</strong><span>Le brouillon lié ({linkedDraftId}) n’est pas disponible. Aucun autre brouillon n’a été sélectionné automatiquement.</span><button type="button" onClick={() => void loadProjects()}>Actualiser</button></div> : null}
    {error ? <div className="cch-alert error"><strong>Service local</strong><span>{error}</span><button type="button" onClick={() => void loadProjects()}>Réessayer</button></div> : null}
    {notice ? <div className={`cch-alert ${noticeSeverity}`} role={noticeSeverity === "warning" ? "alert" : "status"}><strong>{noticeSeverity === "warning" ? "Rapport à conserver" : "Opération vérifiée"}</strong><span>{notice}</span></div> : null}

    <section className="cch-readiness-cards" aria-label="Garde-fous de l’audit transitions">
      <article className={`cch-readiness-card ${audit && !audit.capcut.open ? "is-ok" : "is-warning"}`}><span className="cch-readiness-icon">◉</span><div><span className="cch-kicker">CAPCUT</span><strong>{audit ? audit.capcut.open ? "CapCut ouvert" : "CapCut fermé" : "Détection en cours"}</strong><small>{audit ? audit.capcut.open ? "Ferme CapCut avant toute écriture." : "Prêt pour le contrôle local." : "Le service local vérifie l’application."}</small><button className="cch-card-link" type="button" onClick={() => void loadAudit()} disabled={!projectPath || busy !== ""}>Rafraîchir ↗</button></div></article>
      <article className={`cch-readiness-card ${audit?.mirrorsInSync ? "is-ok" : "is-warning"}`}><span className="cch-readiness-icon">✓</span><div><span className="cch-kicker">MIROIRS SYNCHRONISÉS</span><strong>{audit ? audit.mirrorsInSync ? "Timeline vérifiée" : "À vérifier" : "En attente"}</strong><small>{audit ? `${audit.timelineFiles.length} fichier${audit.timelineFiles.length === 1 ? "" : "s"} de timeline contrôlé${audit.timelineFiles.length === 1 ? "" : "s"}.` : "Les fichiers seront contrôlés après l’audit."}</small><button className="cch-card-link" type="button" onClick={() => focusPanel("cch-timeline")}>Voir l’audit ↗</button></div></article>
      <article className={`cch-readiness-card ${audit?.aligned && audit.videoTrackCount === 2 ? "is-ok" : "is-warning"}`}><span className="cch-readiness-icon">⌁</span><div><span className="cch-kicker">PISTES VIDÉO</span><strong>{audit ? `${audit.videoTrackCount} piste${audit.videoTrackCount === 1 ? "" : "s"}` : "—"}</strong><small>{audit ? audit.aligned && audit.videoTrackCount === 2 ? "Les pistes sont alignées." : `${audit.trackCount} pistes au total · 2 requises.` : "Alignement à contrôler."}</small><button className="cch-card-link" type="button" onClick={() => focusPanel("cch-timeline")}>Voir l’alignement ↗</button></div></article>
      <article className={`cch-readiness-card ${coverage === 100 ? "is-ok" : "is-warning"}`}><span className="cch-readiness-icon">⌘</span><div><span className="cch-kicker">RACCORDS DÉTECTÉS</span><strong>{audit?.cutCount ?? "—"}</strong><small>{audit ? `${audit.transitionRefCount} référence${audit.transitionRefCount === 1 ? "" : "s"} de transition · ${coverage}% couvert.` : "Audit requis."}</small><button className="cch-card-link" type="button" onClick={() => focusPanel("cch-transitions-overview")}>Voir la liste ↗</button></div></article>
    </section>

    <div className="cch-workspace-grid">
    <main className="cch-workspace-main">
    <section id="cch-timeline" className="cch-panel cch-timeline-panel">
      <div className="cch-panel-heading"><div><span className="cch-kicker">TIMELINE DES RACCORDS</span><h2>{audit ? `${audit.cutCount} raccords détectés, piste par piste` : "Détection des segments et raccords"}</h2><small className="cch-panel-subcopy">{audit ? `${audit.segmentCountPerVideoTrack ?? "—"} segments / piste · ${formatDuration(audit.duration)} · ${audit.fps} fps` : "L’audit local prépare la carte des transitions."}</small></div><span className={`cch-proof-pill ${audit?.mirrorsInSync ? "ok" : "bad"}`}>{audit?.mirrorsInSync ? `✓ ${audit.timelineFiles.length} miroir${audit.timelineFiles.length === 1 ? "" : "s"} synchronisé${audit.timelineFiles.length === 1 ? "" : "s"}` : "! Miroirs à contrôler"}</span></div>
      <div className="cch-timeline-layout">
        <div className="cch-track-stack"><div className="cch-time-ruler"><span className="cch-time-ruler-label">TEMPS</span><div>{[0, 15, 30, 45, 60].map((second) => <span key={second}>{formatTime(Math.min(second, audit?.duration || second))}</span>)}</div></div>{audit?.tracks.map((track) => <div className="cch-track-row" key={track.trackIndex}><div className="cch-track-label"><strong>{track.name}</strong><small>{track.segmentCount} segments · {track.transitionCount} transitions{transitionFree ? " · raccords secs" : ""}</small></div><div className="cch-cut-strip">{Array.from({ length: track.cutCount }, (_, index) => { const cut = audit.cuts[index]; const transition = cut?.transitions.find((item) => item && item.tracks.includes(track.trackIndex)); const selected = selectedCut === index + 1; return <button type="button" key={`${track.trackIndex}-${index}`} className={`cch-cut-marker ${transition ? "filled" : transitionFree ? "hard-cut" : "empty"} ${selected ? "selected" : ""}`} title={`Raccord ${index + 1} · ${transition?.name || "sans transition"}`} onClick={() => setSelectedCut(index + 1)}><span>{transition ? categoryGlyph(transition.category) : transitionFree ? "—" : "·"}</span></button>; })}</div></div>) || <div className="cch-empty-state">Lance le moteur local pour cartographier les pistes.</div>}</div>
      </div>
    </section>

    <section className={`cch-hard-cut-panel ${transitionFree ? "clear" : ""}`} aria-label="Mode sans transition">
      <div className="cch-hard-cut-copy">
        <span className="cch-kicker">NETTOYAGE GLOBAL</span>
        <h2>{transitionFree ? "Timeline sans transition" : "Retirer toutes les transitions"}</h2>
        <p>{transitionFree
          ? "Les pistes et les segments sont conservés. Chaque raccord est maintenant un raccord sec, sans effet de transition."
          : "Un seul bouton retire les transitions déjà présentes sur toutes les pistes et tous les raccords, sans supprimer les segments ni modifier leur ordre."}</p>
      </div>
      <div className="cch-hard-cut-action">
        <div className="cch-hard-cut-count"><strong>{audit ? audit.transitionRefCount : "—"}</strong><small>références à retirer</small></div>
        <button className="cch-button danger" type="button" onClick={() => void removeAllTransitions()} disabled={!canRemoveAll} aria-label="Retirer toutes les transitions et conserver les raccords secs">
          {busy === "removing" ? "Suppression…" : transitionFree ? "Déjà sans transition" : audit?.capcut.open ? "Fermer CapCut d’abord" : audit?.transitionRefCount ? "Retirer en un clic" : "Aucune transition détectée"}
        </button>
      </div>
    </section>

    <div id="cch-transitions-overview" className="cch-two-col cch-overview-grid">
      <section className="cch-panel"><div className="cch-panel-heading"><div><span className="cch-kicker">INVENTAIRE RÉEL</span><h2>Transitions détectées</h2></div><span className="cch-count-badge">{audit?.transitionMaterialCount ?? 0} matériaux</span></div><div className="cch-category-bars">{categoryRows.map(([category, count]) => <div key={category} className="cch-category-row"><div><span className={categoryClass(category)}>{categoryGlyph(category)} {category}</span><small>{count} occurrence{count > 1 ? "s" : ""}</small></div><div className="cch-bar"><i style={{ width: `${Math.min(100, Math.round((count / Math.max(...categoryRows.map(([, value]) => value), 1)) * 100))}%` }} /></div></div>)}</div><div className="cch-transition-list">{(audit?.transitions || []).slice(0, 12).map((transition) => <div className="cch-transition-item" key={transition.id}><span className={categoryClass(transition.category)}>{categoryGlyph(transition.category)}</span><div><strong>{transition.name}</strong><small>{transition.category} · {transition.occurrences} occurrence{transition.occurrences > 1 ? "s" : ""} · piste{transition.tracks.length > 1 ? "s" : ""} {transition.tracks.map((track) => track + 1).join(", ")}</small></div><b>{transition.local ? "LOCAL" : "À vérifier"}</b></div>)}</div>{audit?.transitions.length && audit.transitions.length > 12 ? <p className="cch-muted-note">+ {audit.transitions.length - 12} autres références présentes dans le brouillon.</p> : null}</section>

      <section className="cch-panel cch-template-panel"><div className="cch-panel-heading"><div><span className="cch-kicker">SUGGESTIONS LOCALES</span><h2>Templates de rythme</h2></div><span className="cch-count-badge violet">Basés sur l’inventaire</span></div><div className="cch-template-list">{(audit?.suggestions || []).map((suggestion) => <button type="button" key={suggestion.id} className={`cch-template-card ${selectedSuggestion?.id === suggestion.id ? "selected" : ""}`} onClick={() => setSelectedTemplate(suggestion.id)}><div className="cch-template-top"><span>{suggestion.name}</span><strong>{suggestion.fit}%</strong></div><small>{suggestion.tone}</small><p>{suggestion.description}</p><div className="cch-template-recipe">{suggestion.recipe}</div></button>)}</div>{selectedSuggestion ? <div className="cch-template-foot"><strong>Recommandation pour ce projet</strong><span>{selectedSuggestion.recommendation}</span><small>{selectedSuggestion.cutCount} raccords · analyse de {selectedSuggestion.basedOn} références</small></div> : <div className="cch-empty-state compact">Les templates apparaîtront après l’audit.</div>}</section>
      <section className="cch-panel cch-local-templates-panel"><div className="cch-panel-heading"><div><span className="cch-kicker">STOCKAGE LOCAL</span><h2>Templates locaux</h2></div><span className="cch-count-badge">{customTemplates.length}</span></div>{customTemplates.length ? <div className="cch-local-template-list">{customTemplates.slice(0, 4).map((template) => <button type="button" key={template.id} className="cch-local-template-row" onClick={() => editCustomTemplate(template)}><strong>{template.name}</strong><small>{template.steps.length} étape{template.steps.length > 1 ? "s" : ""} · local</small><span>⋮</span></button>)}</div> : <div className="cch-empty-state compact">Aucun template personnel. Crée une séquence réutilisable sur cette machine.</div>}<button className="cch-button subtle cch-full-width" type="button" onClick={startNewCustomTemplate} disabled={busy !== ""}>＋ Nouveau template local</button><small className="cch-local-note">Les templates restent sur cette machine et ne sont jamais envoyés dans le cloud.</small></section>
    </div>

    <section className="cch-panel cch-custom-template-panel">
      <div className="cch-panel-heading"><div><span className="cch-kicker">MES TEMPLATES</span><h2>Construire un template de transitions</h2></div><div className="cch-custom-template-heading-actions"><span className="cch-count-badge violet">{customTemplates.length} enregistré{customTemplates.length > 1 ? "s" : ""}</span><button className="cch-button subtle" type="button" onClick={startNewCustomTemplate} disabled={busy !== ""}>＋ Nouveau</button></div></div>
      <div className="cch-custom-template-layout">
        <div className="cch-custom-template-builder">
          <label className="cch-template-name-field"><span>Nom du template</span><input value={customTemplateName} onChange={(event) => setCustomTemplateName(event.currentTarget.value)} placeholder="Ex. Rythme rapide" maxLength={60} /></label>
          <div className="cch-template-steps-heading"><span>SÉQUENCE RÉPÉTÉE SUR LES RACCORDS</span><small>{customTemplateSteps.length} étape{customTemplateSteps.length > 1 ? "s" : ""} · maximum 24</small></div>
          <div className="cch-custom-template-steps">{customTemplateSteps.map((slug, index) => <div className="cch-custom-template-step" key={`${index}-${slug}`}><b>{String(index + 1).padStart(2, "0")}</b><select aria-label={`Transition ${index + 1} du template`} value={slug} onChange={(event) => setCustomTemplateSteps((current) => current.map((currentSlug, stepIndex) => stepIndex === index ? event.currentTarget.value : currentSlug))} disabled={!audit || busy !== ""}>{(audit?.availableTransitions || []).map((transition) => <option key={transition.slug} value={transition.slug}>{transition.name} · {transition.category}</option>)}</select><button className="cch-template-step-remove" type="button" onClick={() => removeCustomTemplateStep(index)} disabled={customTemplateSteps.length <= 1 || busy !== ""} aria-label={`Supprimer l’étape ${index + 1}`}>×</button></div>)}</div>
          <div className="cch-custom-template-actions"><button className="cch-button subtle" type="button" onClick={addCustomTemplateStep} disabled={!audit || busy !== "" || customTemplateSteps.length >= 24}>＋ Ajouter une étape</button><button className="cch-button primary" type="button" onClick={saveCustomTemplate} disabled={!audit || busy !== "" || !customTemplateSteps.length}>{editingTemplateId ? "Mettre à jour le template" : "Enregistrer le template"}</button></div>
          <small className="cch-custom-template-note">Le template est conservé localement sur cet appareil. Il se répète si la timeline contient plus de raccords que d’étapes.</small>
        </div>
        <div className="cch-custom-template-saved"><span className="cch-kicker">TEMPLATES ENREGISTRÉS</span>{customTemplates.length ? customTemplates.map((template) => <article className={`cch-custom-template-card ${editingTemplateId === template.id ? "selected" : ""}`} key={template.id}><div className="cch-custom-template-card-top"><strong>{template.name}</strong><span>{template.steps.length} étape{template.steps.length > 1 ? "s" : ""}</span></div><p>{template.steps.map(transitionName).join(" → ")}</p><div className="cch-custom-template-card-actions"><button className="cch-button subtle" type="button" onClick={() => editCustomTemplate(template)} disabled={busy !== ""}>Modifier</button><button className="cch-button primary" type="button" onClick={() => void applyCustomTemplate(template)} disabled={!canWrite}>{busy === "applying" ? "Écriture…" : "Appliquer partout"}</button><button className="cch-template-delete" type="button" onClick={() => deleteCustomTemplate(template)} disabled={busy !== ""}>Supprimer</button></div></article>) : <p className="cch-muted-note">Aucun template personnel. Compose ta première séquence.</p>}</div>
      </div>
    </section>

    <section className="cch-operation-grid"><div className="cch-action-card"><div><span className="cch-kicker">ÉCRITURE CONTRÔLÉE</span><h2>Appliquer le plan complet</h2><p>Choisis une transition locale puis applique-la à tous les raccords des pistes vidéo. Les quatre miroirs sont vérifiés après l’écriture.</p></div><div className="cch-action-meta"><label className="cch-transition-picker"><span>TRANSITION SUR TOUS LES RACCORDS</span><select aria-label="Transition à appliquer partout" value={selectedTransitionSlug} onChange={(event) => setSelectedTransitionSlug(event.currentTarget.value)} disabled={!audit || busy !== ""}>{(audit?.availableTransitions || []).map((transition) => <option key={transition.slug} value={transition.slug}>{transition.name} · {transition.category}</option>)}</select></label><span>{applyBlockReason(audit, busy)}</span><button className="cch-button primary" type="button" onClick={() => void applyTransitions()} disabled={!canApply}>{busy === "applying" ? "Écriture…" : canApply ? "Appliquer partout et vérifier" : applyBlockReason(audit, busy)}</button></div></div><div className="cch-restore-card"><div><span className="cch-kicker">RETOUR ARRIÈRE</span><h2>Journal & restauration</h2><p>{latestBackup ? "Une sauvegarde vérifiée de la dernière opération de transitions est disponible." : "Aucune sauvegarde de transition dans ce journal local."}</p></div><button className="cch-button subtle" type="button" onClick={() => void restoreTransitions()} disabled={!latestBackup || busy !== "" || Boolean(audit?.capcut.open)}>{busy === "restoring" ? "Restauration…" : "Restaurer la dernière"}</button></div></section>

    <section className="cch-bottom-grid"><div className="cch-checklist"><div className="cch-panel-heading"><div><span className="cch-kicker">À NE PAS OUBLIER</span><h2>Checklist avant export</h2></div></div><div className="cch-check-items"><span>✓ Prévisualiser les raccords sur le beat audio</span><span>✓ Contrôler les micro-segments et les textes incrustés</span><span>✓ Vérifier qu’aucun effet Pro ou watermark ne s’est glissé</span><span>✓ Relire les quatre miroirs après toute modification manuelle</span><span>✓ Export final : 1080×1920, 30 fps, musique autorisée</span><span>✓ Conserver les droits sur les vidéos et la musique utilisées</span></div></div><div id="cch-history" className="cch-history"><div className="cch-panel-heading"><div><span className="cch-kicker">JOURNAL LOCAL</span><h2>Dernières opérations</h2></div></div>{history.length ? <div className="cch-history-list">{history.slice(0, 5).map((entry) => <div key={entry.id || entry.operationId || entry.at}><span className={`cch-history-dot ${entry.type.includes("restore") ? "restore" : entry.type.includes("remove-all") ? "remove" : ""}`} /><div><strong>{historyLabel(entry.type)}</strong><small>{new Date(entry.at).toLocaleString("fr-FR")} · {entry.status}</small></div></div>)}</div> : <p className="cch-muted-note">Le journal se remplira après la première écriture contrôlée.</p>}</div></section>
    </main>

    <aside className="cch-workspace-rail" aria-label="Contrôles du raccord sélectionné">
      {selectedCutData && inspectorOpen ? <section className="cch-inspector" aria-label="Inspecteur du raccord" aria-live="polite">
        <div className="cch-inspector-title-row"><h2>Inspecteur du raccord</h2><button type="button" onClick={() => setInspectorOpen(false)} aria-label="Fermer l’inspecteur">×</button></div>
        <div className="cch-inspector-meta"><span>Raccord {String(selectedCutData.number).padStart(2, "0")}</span><small>{selectedCutData.number} sur {audit?.cutCount || 0}</small><time>{formatInspectorTime(selectedCutPreviewPosition)}</time></div>

        <div className="cch-inspector-section">
          <h3>Transition</h3>
          <dl className="cch-inspector-definition-list">
            <div><dt>Type</dt><dd><span aria-hidden="true">→</span>{selectedCutType}</dd></div>
            <div><dt>Durée</dt><dd>{selectedCutTransitionDuration ? `${selectedCutTransitionDuration.toFixed(2)} s` : "—"}{selectedCutTransitionDuration && audit ? <small>({Math.max(1, Math.round(selectedCutTransitionDuration * audit.fps))} images)</small> : null}</dd></div>
            <div><dt>Direction</dt><dd>{selectedCutTransitions.length ? selectedCutOverlaps ? "Entrée + sortie" : "Sortie du plan précédent" : "—"}</dd></div>
            <div><dt>Fondu</dt><dd>{selectedCutOverlaps ? "50 % entrée / 50 % sortie" : "—"}</dd></div>
          </dl>
          <div className="cch-inspector-audit-strip"><span>Pistes {selectedCutTrackLabel}</span><b className={selectedCutConfidence === "Élevée" ? "is-positive" : "is-warning"}>{selectedCutConfidence}</b></div>
        </div>

        <div className="cch-inspector-section cch-plans-section">
          <h3>Plans</h3>
          <div className="cch-plan-row"><span>Avant</span><CutPreviewImage src={cutPreviewUrl("before")} label={`Plan avant le raccord ${selectedCutData.number}`} /><div><strong>Plan {String(selectedCutData.number).padStart(2, "0")}</strong><small>{formatInspectorTime(Math.max(0, selectedCutPreviewPosition - 0.08))}</small></div></div>
          <div className="cch-plan-row"><span>Après</span><CutPreviewImage src={cutPreviewUrl("after")} label={`Plan après le raccord ${selectedCutData.number}`} /><div><strong>Plan {String(selectedCutData.number + 1).padStart(2, "0")}</strong><small>{formatInspectorTime(selectedCutPreviewPosition + 0.08)}</small></div></div>
        </div>

        <details className="cch-inspector-note-details" open={Boolean(selectedCutNote)}>
          <summary>Remarque locale <span>{selectedCutNote ? "Modifiée" : "Ajouter"}</span></summary>
          <textarea value={selectedCutNote} onChange={(event) => setCutNotes((current) => ({ ...current, [selectedCutData.number]: event.currentTarget.value }))} placeholder="Ajouter une remarque sur ce raccord…" rows={3} />
        </details>

        <div className="cch-inspector-navigation"><span>Navigation</span><div><button type="button" onClick={() => setSelectedCut((current) => Math.max(1, current - 1))} disabled={selectedCut <= 1}>← <span>Précédent<small>Raccord {String(Math.max(1, selectedCut - 1)).padStart(2, "0")}</small></span></button><button type="button" onClick={() => setSelectedCut((current) => Math.min(audit?.cutCount || 1, current + 1))} disabled={selectedCut >= (audit?.cutCount || 1)}><span>Suivant<small>Raccord {String(Math.min(audit?.cutCount || 1, selectedCut + 1)).padStart(2, "0")}</small></span> →</button></div></div>
      </section> : <button className="cch-inspector-reopen" type="button" onClick={() => setInspectorOpen(true)}>Afficher l’inspecteur du raccord</button>}

      <section className="cch-rail-actions" aria-label="Actions sur les transitions">
        <button className="cch-rail-apply" type="button" onClick={() => void applyTransitions()} disabled={!canApply}><span>✓</span><strong>{busy === "applying" ? "Application…" : "Appliquer et vérifier"}</strong><small>{canApply ? "Prêt à appliquer sur les pistes du projet" : applyBlockReason(audit, busy)}</small></button>
        <button className="cch-rail-remove" type="button" onClick={() => setDangerArmed(true)} disabled={!canRemoveAll}><span>⌫</span><strong>{busy === "removing" ? "Suppression…" : transitionFree ? "Aucune transition à retirer" : "Retirer toutes les transitions"}</strong><small>Conserver les plans et créer des raccords secs</small></button>
        {dangerArmed ? <div className="cch-danger-confirm" role="alert"><strong>Confirmer la suppression</strong><p>{audit?.transitionRefCount || 0} référence{audit?.transitionRefCount === 1 ? "" : "s"} sera retirée. Un backup est créé avant l’écriture.</p><div><button type="button" onClick={() => void removeAllTransitions()} disabled={!canRemoveAll}>Confirmer</button><button type="button" onClick={() => setDangerArmed(false)}>Annuler</button></div></div> : null}
      </section>

      <section className="cch-rail-activity" aria-label="Activité locale">
        <h2>Activité locale</h2>
        <div className="cch-rail-activity-list">
          {history.slice(0, 2).map((entry) => <div key={entry.id || entry.operationId || entry.at}><span className={`cch-history-dot ${entry.type.includes("restore") ? "restore" : entry.type.includes("remove-all") ? "remove" : ""}`} /><div><strong>{historyLabel(entry.type)}</strong><small>{new Date(entry.at).toLocaleString("fr-FR")} · {entry.status}</small></div></div>)}
          {!history.length && audit ? <><div><span className="cch-history-dot" /><div><strong>Audit local terminé</strong><small>{audit.cutCount} raccords réellement analysés</small></div></div><div><span className={`cch-history-dot ${audit.mirrorsInSync ? "" : "remove"}`} /><div><strong>{audit.mirrorsInSync ? "Miroirs synchronisés" : "Miroirs à contrôler"}</strong><small>{audit.timelineFiles.length} fichiers vérifiés localement</small></div></div></> : null}
          {latestBackup ? <div><span className="cch-history-dot backup" /><div><strong>Backup disponible</strong><small>Sauvegarde locale vérifiée</small></div></div> : null}
        </div>
        <button type="button" onClick={() => focusPanel("cch-history")}>Voir l’historique complet →</button>
      </section>
    </aside>
    </div>
  </div>;
}
