"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";

const API_ROOT = "http://127.0.0.1:8789";

type Transition = {
  id: string;
  name: string;
  category: string;
  duration: number;
  path: string;
  resourceId: string;
  local: boolean;
  occurrences: number;
  boundaries: number[];
  tracks: number[];
};

type AvailableTransition = { slug: string; name: string; category: string };
type TransitionTemplate = { id: string; name: string; steps: string[] };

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

type Project = { projectPath: string; name: string; duration?: number; auditError?: string };
type HistoryEntry = { id?: string; operationId?: string; type: string; status: string; at: string; backup?: string; before?: AuditSummary; after?: AuditSummary };
type AuditSummary = { videoTrackCount: number; segmentCountPerVideoTrack: number | null; cutCount: number; transitionRefCount: number; transitionMaterialCount: number; coveragePercent: number; mirrorsInSync: boolean };
type TransitionRemovalResult = { removed_transition_reference_count?: number; removed_transition_material_count?: number };

type ApiEnvelope = { audit: Audit; history: HistoryEntry[] };

const CUSTOM_TEMPLATES_STORAGE_KEY = "track-content-capcut-transition-templates";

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

export default function CapCutControlRoom() {
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectPath, setProjectPath] = useState("");
  const [audit, setAudit] = useState<Audit | null>(null);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [selectedTemplate, setSelectedTemplate] = useState("viral-clean");
  const [selectedTransitionSlug, setSelectedTransitionSlug] = useState("fondu-panneau");
  const [customTemplates, setCustomTemplates] = useState<TransitionTemplate[]>([]);
  const [customTemplateName, setCustomTemplateName] = useState("");
  const [customTemplateSteps, setCustomTemplateSteps] = useState<string[]>(["fondu-panneau"]);
  const [customTemplatesLoaded, setCustomTemplatesLoaded] = useState(false);
  const [editingTemplateId, setEditingTemplateId] = useState("");
  const [selectedCut, setSelectedCut] = useState(1);
  const [busy, setBusy] = useState<"loading" | "applying" | "removing" | "restoring" | "" >("loading");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const auditRequestId = useRef(0);

  const loadProjects = useCallback(async () => {
    setBusy("loading");
    setError("");
    setAudit(null);
    setHistory([]);
    setNotice("");
    try {
      const result = await requestJson<{ projects: Project[]; defaultProject: string }>("/api/capcut/control/projects");
      const nextProjects = result.projects || [];
      setProjects(nextProjects);
      setProjectPath((current) => current && nextProjects.some((project) => project.projectPath === current)
        ? current
        : result.defaultProject || nextProjects[0]?.projectPath || "");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Le service local CapCut est indisponible.");
    } finally {
      setBusy("");
    }
  }, []);

  const loadAudit = useCallback(async (pathValue = projectPath) => {
    if (!pathValue) return;
    const requestId = auditRequestId.current + 1;
    auditRequestId.current = requestId;
    setBusy("loading");
    setError("");
    setNotice("");
    setAudit(null);
    setHistory([]);
    try {
      const result = await requestJson<ApiEnvelope>(`/api/capcut/control/audit?projectPath=${encodeURIComponent(pathValue)}`);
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
    } catch (cause) {
      if (requestId !== auditRequestId.current) return;
      setError(cause instanceof Error ? cause.message : "L’audit CapCut a échoué.");
    } finally {
      if (requestId === auditRequestId.current) setBusy("");
    }
  }, [projectPath]);

  useEffect(() => {
    const timer = window.setTimeout(() => void loadProjects(), 0);
    return () => window.clearTimeout(timer);
  }, [loadProjects]);
  useEffect(() => {
    if (!projectPath) return;
    const timer = window.setTimeout(() => void loadAudit(projectPath), 0);
    return () => window.clearTimeout(timer);
  }, [loadAudit, projectPath]);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      try {
        const stored = JSON.parse(window.localStorage.getItem(CUSTOM_TEMPLATES_STORAGE_KEY) || "[]");
        if (Array.isArray(stored)) {
          setCustomTemplates(stored.filter((template): template is TransitionTemplate => Boolean(template && typeof template.id === "string" && typeof template.name === "string" && Array.isArray(template.steps) && template.steps.every((step: unknown) => typeof step === "string"))));
        }
      } catch {
        setCustomTemplates([]);
      } finally {
        setCustomTemplatesLoaded(true);
      }
    }, 0);
    return () => window.clearTimeout(timer);
  }, []);
  useEffect(() => {
    if (!customTemplatesLoaded) return;
    try {
      window.localStorage.setItem(CUSTOM_TEMPLATES_STORAGE_KEY, JSON.stringify(customTemplates));
    } catch {
      // CapCut audit remains usable when browser storage is disabled or full.
    }
  }, [customTemplates, customTemplatesLoaded]);

  const selectedCutData = audit?.cuts.find((cut) => cut.number === selectedCut) || audit?.cuts[0] || null;
  const selectedSuggestion = audit?.suggestions.find((suggestion) => suggestion.id === selectedTemplate) || audit?.suggestions[0] || null;
  const selectedTransition = audit?.availableTransitions.find((transition) => transition.slug === selectedTransitionSlug);
  const latestBackup = history.find((entry) => (entry.type === "transitions-apply" || entry.type === "transitions-remove-all") && entry.backup)?.backup || "";
  const coverage = audit?.tracks.length ? Math.min(...audit.tracks.map((track) => track.coveragePercent)) : 0;
  const transitionFree = Boolean(audit && audit.transitionRefCount === 0 && audit.transitionMaterialCount === 0 && audit.tracks.every((track) => track.transitionCount === 0));
  const canWrite = Boolean(audit && !busy && audit.capcut.detectable && !audit.capcut.open && audit.mirrorsInSync && audit.aligned && audit.videoTrackCount === 2 && audit.cutCount > 0);
  const canApply = Boolean(canWrite && selectedTransition);
  const canRemoveAll = Boolean(audit && !busy && audit.capcut.detectable && !audit.capcut.open && audit.mirrorsInSync && audit.transitionRefCount > 0);
  const categoryRows = useMemo(() => Object.entries(audit?.categoryCounts || {}).sort((a, b) => b[1] - a[1]), [audit]);

  const applyTransitionPlan = async (label: string, selection: { transitionSlug?: string; transitionSequence?: string[] }) => {
    if (!audit || !canWrite) return;
    const confirmed = window.confirm(`Appliquer ${label} aux ${audit.cutCount} raccords détectés sur ${audit.videoTrackCount} piste(s) vidéo ? Un backup sera créé avant l’écriture.`);
    if (!confirmed) return;
    setBusy("applying");
    setError("");
    setNotice("");
    try {
      const result = await requestJson<ApiEnvelope & { historyEntry?: HistoryEntry }>("/api/capcut/control/transitions/apply", { method: "POST", body: JSON.stringify({ projectPath, confirm: true, ...selection }) });
      setAudit(result.audit);
      setHistory(result.history || []);
      setNotice(`${label} appliqué et vérifié : ${result.audit.transitionRefCount} références de transitions. Backup créé automatiquement.`);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "L’écriture CapCut a échoué.");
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
    try {
      const result = await requestJson<ApiEnvelope>("/api/capcut/control/transitions/restore", { method: "POST", body: JSON.stringify({ projectPath, backup: latestBackup, confirm: true }) });
      setAudit(result.audit);
      setHistory(result.history || []);
      setNotice("Sauvegarde restaurée et vérifiée.");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "La restauration CapCut a échoué.");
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
    try {
      const result = await requestJson<ApiEnvelope & { historyEntry?: HistoryEntry; result?: TransitionRemovalResult }>("/api/capcut/control/transitions/remove-all", { method: "POST", body: JSON.stringify({ projectPath, confirm: true }) });
      setAudit(result.audit);
      setHistory(result.history || []);
      const removedReferences = result.result?.removed_transition_reference_count ?? 0;
      const removedMaterials = result.result?.removed_transition_material_count ?? 0;
      const dryCuts = result.audit.cutCount;
      setNotice(`Mode sans transition vérifié : ${removedReferences} références et ${removedMaterials} matériaux supprimés, ${result.audit.videoTrackCount} piste(s) et ${result.audit.segmentCountPerVideoTrack ?? "les"} segment(s) conservés, ${dryCuts} raccord(s) sec(s). Backup créé automatiquement.`);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Le retrait des transitions CapCut a échoué.");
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
    setCustomTemplates((current) => current.some((item) => item.id === id)
      ? current.map((item) => item.id === id ? template : item)
      : [...current, template]);
    setEditingTemplateId(id);
    setCustomTemplateName(name);
    setNotice(`Template « ${name} » enregistré localement.`);
  };

  const editCustomTemplate = (template: TransitionTemplate) => {
    setEditingTemplateId(template.id);
    setCustomTemplateName(template.name);
    setCustomTemplateSteps(template.steps);
  };

  const deleteCustomTemplate = (template: TransitionTemplate) => {
    setCustomTemplates((current) => current.filter((item) => item.id !== template.id));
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

  return <div className="cch-room">
    <section className="cch-hero">
      <div>
        <p className="ccs-eyebrow">CAPCUT CONTROL ROOM / LOCAL</p>
        <h1>Piloter le montage<br /><em>avec preuve.</em></h1>
        <p className="cch-hero-copy">Une vue de contrôle pour savoir ce qui existe réellement dans le brouillon, décider d’un langage de transitions et écrire seulement après validation.</p>
      </div>
      <div className={`cch-live-status ${audit?.capcut.open ? "open" : ""}`}><span className="cch-live-dot" /><div><strong>{audit?.capcut.open ? "CapCut ouvert" : "CapCut prêt à écrire"}</strong><small>{audit?.capcut.open ? "Ferme CapCut manuellement avant toute écriture." : "L’écriture reste locale et sauvegardée."}</small></div></div>
    </section>

    <section className="cch-project-bar">
      <div><span className="cch-kicker">BROUILLON CAPCUT</span><strong>{audit?.name || "Détection en cours"}</strong><small>{audit?.projectPath || "Le service local cherche les projets disponibles."}</small></div>
      <div className="cch-project-actions"><select aria-label="Projet CapCut" value={projectPath} onChange={(event) => setProjectPath(event.currentTarget.value)} disabled={!projects.length || busy !== ""}>{projects.map((project) => <option key={project.projectPath} value={project.projectPath}>{project.name}</option>)}</select><button className="cch-button subtle" type="button" onClick={() => void loadAudit()} disabled={!projectPath || busy !== ""}>↻ Actualiser</button></div>
    </section>

    {error ? <div className="cch-alert error"><strong>Service local</strong><span>{error}</span><button type="button" onClick={() => void loadProjects()}>Réessayer</button></div> : null}
    {notice ? <div className="cch-alert success"><strong>Opération vérifiée</strong><span>{notice}</span></div> : null}

    <section className="cch-stat-grid" aria-label="Résumé du brouillon">
      <div className="cch-stat"><span>Pistes vidéo</span><strong>{audit?.videoTrackCount ?? "—"}</strong><small>{audit ? `${audit.trackCount} pistes au total` : "En attente de l’audit"}</small></div>
      <div className="cch-stat violet"><span>Segments / piste</span><strong>{audit?.segmentCountPerVideoTrack ?? "—"}</strong><small>{audit?.aligned ? "Pistes alignées" : "Alignement à contrôler"}</small></div>
      <div className="cch-stat lime"><span>Raccords uniques</span><strong>{audit?.cutCount ?? "—"}</strong><small>{audit ? `${formatDuration(audit.duration)} · ${audit.fps} fps` : "Coupes détectées automatiquement"}</small></div>
      <div className={`cch-stat ${coverage === 100 ? "lime" : "warning"}`}><span>Couverture transitions</span><strong>{audit ? `${coverage}%` : "—"}</strong><small>{audit ? `${audit.transitionRefCount} références vérifiées` : "Références CapCut"}</small></div>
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

    <section className="cch-panel cch-timeline-panel">
      <div className="cch-panel-heading"><div><span className="cch-kicker">ANATOMIE DE LA TIMELINE</span><h2>{audit ? `${audit.cutCount} raccords détectés, piste par piste` : "Détection des segments et raccords"}</h2></div><span className={`cch-proof-pill ${audit?.mirrorsInSync ? "ok" : "bad"}`}>{audit?.mirrorsInSync ? `✓ ${audit.timelineFiles.length} miroir${audit.timelineFiles.length === 1 ? "" : "s"} synchronisé${audit.timelineFiles.length === 1 ? "" : "s"}` : "! Miroirs à contrôler"}</span></div>
      <div className="cch-track-stack">{audit?.tracks.map((track) => <div className="cch-track-row" key={track.trackIndex}><div className="cch-track-label"><strong>{track.name}</strong><small>{track.segmentCount} segments · {track.transitionCount} transitions{transitionFree ? " · raccords secs" : ""}</small></div><div className="cch-cut-strip">{Array.from({ length: track.cutCount }, (_, index) => { const cut = audit.cuts[index]; const transition = cut?.transitions.find((item) => item && item.tracks.includes(track.trackIndex)); const selected = selectedCut === index + 1; return <button type="button" key={`${track.trackIndex}-${index}`} className={`cch-cut-marker ${transition ? "filled" : transitionFree ? "hard-cut" : "empty"} ${selected ? "selected" : ""}`} title={`Raccord ${index + 1} · ${transition?.name || "sans transition"}`} onClick={() => setSelectedCut(index + 1)}><span>{transition ? categoryGlyph(transition.category) : transitionFree ? "—" : "·"}</span></button>; })}</div></div>) || <div className="cch-empty-state">Lance le moteur local pour cartographier les pistes.</div>}</div>
      {selectedCutData ? <div className="cch-cut-detail"><div><span className="cch-kicker">RACCORD {String(selectedCutData.number).padStart(2, "0")}</span><strong>{formatTime(selectedCutData.atSeconds)}</strong></div><div className="cch-cut-detail-copy"><span>{selectedCutData.transitions.filter(Boolean).length ? selectedCutData.transitions.filter(Boolean).map((transition) => transition?.name).join(" · ") : transitionFree ? "Raccord sec · aucune transition" : "Aucune transition détectée sur ce raccord"}</span><small>{selectedCutData.tracks.map((track) => `Piste ${track.trackIndex + 1} · ${track.rightDuration < 0.08 ? "micro-segment" : `${track.rightDuration.toFixed(2)} s`}`).join(" / ")}</small></div><div className="cch-step-buttons"><button type="button" onClick={() => setSelectedCut((current) => Math.max(1, current - 1))} disabled={selectedCut <= 1}>←</button><button type="button" onClick={() => setSelectedCut((current) => Math.min(audit?.cutCount || 1, current + 1))} disabled={selectedCut >= (audit?.cutCount || 1)}>→</button></div></div> : null}
    </section>

    <div className="cch-two-col">
      <section className="cch-panel"><div className="cch-panel-heading"><div><span className="cch-kicker">INVENTAIRE RÉEL</span><h2>Transitions détectées</h2></div><span className="cch-count-badge">{audit?.transitionMaterialCount ?? 0} matériaux</span></div><div className="cch-category-bars">{categoryRows.map(([category, count]) => <div key={category} className="cch-category-row"><div><span className={categoryClass(category)}>{categoryGlyph(category)} {category}</span><small>{count} occurrence{count > 1 ? "s" : ""}</small></div><div className="cch-bar"><i style={{ width: `${Math.min(100, Math.round((count / Math.max(...categoryRows.map(([, value]) => value), 1)) * 100))}%` }} /></div></div>)}</div><div className="cch-transition-list">{(audit?.transitions || []).slice(0, 12).map((transition) => <div className="cch-transition-item" key={transition.id}><span className={categoryClass(transition.category)}>{categoryGlyph(transition.category)}</span><div><strong>{transition.name}</strong><small>{transition.category} · {transition.occurrences} occurrence{transition.occurrences > 1 ? "s" : ""} · piste{transition.tracks.length > 1 ? "s" : ""} {transition.tracks.map((track) => track + 1).join(", ")}</small></div><b>{transition.local ? "LOCAL" : "À vérifier"}</b></div>)}</div>{audit?.transitions.length && audit.transitions.length > 12 ? <p className="cch-muted-note">+ {audit.transitions.length - 12} autres références présentes dans le brouillon.</p> : null}</section>

      <section className="cch-panel cch-template-panel"><div className="cch-panel-heading"><div><span className="cch-kicker">SUGGESTIONS LOCALES</span><h2>Templates de rythme</h2></div><span className="cch-count-badge violet">Basés sur l’inventaire</span></div><div className="cch-template-list">{(audit?.suggestions || []).map((suggestion) => <button type="button" key={suggestion.id} className={`cch-template-card ${selectedSuggestion?.id === suggestion.id ? "selected" : ""}`} onClick={() => setSelectedTemplate(suggestion.id)}><div className="cch-template-top"><span>{suggestion.name}</span><strong>{suggestion.fit}%</strong></div><small>{suggestion.tone}</small><p>{suggestion.description}</p><div className="cch-template-recipe">{suggestion.recipe}</div></button>)}</div>{selectedSuggestion ? <div className="cch-template-foot"><strong>Recommandation pour ce projet</strong><span>{selectedSuggestion.recommendation}</span><small>{selectedSuggestion.cutCount} raccords · analyse de {selectedSuggestion.basedOn} références</small></div> : <div className="cch-empty-state compact">Les templates apparaîtront après l’audit.</div>}</section>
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

    <section className="cch-bottom-grid"><div className="cch-checklist"><div className="cch-panel-heading"><div><span className="cch-kicker">À NE PAS OUBLIER</span><h2>Checklist avant export</h2></div></div><div className="cch-check-items"><span>✓ Prévisualiser les raccords sur le beat audio</span><span>✓ Contrôler les micro-segments et les textes incrustés</span><span>✓ Vérifier qu’aucun effet Pro ou watermark ne s’est glissé</span><span>✓ Relire les quatre miroirs après toute modification manuelle</span><span>✓ Export final : 1080×1920, 30 fps, musique autorisée</span><span>✓ Conserver les droits sur les vidéos et la musique utilisées</span></div></div><div className="cch-history"><div className="cch-panel-heading"><div><span className="cch-kicker">JOURNAL LOCAL</span><h2>Dernières opérations</h2></div></div>{history.length ? <div className="cch-history-list">{history.slice(0, 5).map((entry) => <div key={entry.id || entry.operationId || entry.at}><span className={`cch-history-dot ${entry.type.includes("restore") ? "restore" : entry.type.includes("remove-all") ? "remove" : ""}`} /><div><strong>{historyLabel(entry.type)}</strong><small>{new Date(entry.at).toLocaleString("fr-FR")} · {entry.status}</small></div></div>)}</div> : <p className="cch-muted-note">Le journal se remplira après la première écriture contrôlée.</p>}</div></section>
  </div>;
}
