"use client";

import { useEffect, useMemo, useState } from "react";
import Image from "next/image";
import {
  cloneProductionProject,
  makeDefaultProductionProject,
  parseContentProductionProject,
  PRODUCTION_CONTENT_TYPES,
  PRODUCTION_FORMATS,
  PRODUCTION_NICHES,
  PRODUCTION_VOICE_CHECKS,
  type AssetStatus,
  type ContentProductionProject,
  type ProductionAsset,
  type ProductionRole,
  type ProductionScene,
  type ProductionStage,
  type ProductionStageId,
  type RightsChoice,
} from "../domain/content-production";
import { nicheCandidates } from "../features/niches/niche-analysis";
import { contentLibraryChannels } from "../features/ideas/content-library";

const STORAGE_KEY = "track-content-production-studio-v1";
const CUSTOM_NICHES_KEY = "track-content-production-niches-v1";
const CUSTOM_TYPES_KEY = "track-content-production-types-v1";

const STATUS_LABELS: Record<ProductionStage["status"], string> = {
  idee: "Idée",
  brief: "Brief",
  "a-generer": "À générer",
  genere: "Généré",
  "a-verifier": "À vérifier",
  valide: "Validé",
  monte: "Monté",
  publie: "Publié",
};

const RIGHTS_LABELS: Record<RightsChoice, string> = {
  "creation-originale": "Création originale",
  owned: "Je possède les droits",
  licensed: "Licence vérifiée",
  "public-domain": "Domaine public",
  "permission-pending": "Autorisation en attente",
  unknown: "Droits inconnus",
};

const ASSET_STATUS_OPTIONS: AssetStatus[] = ["à documenter", "à vérifier", "validée", "rejetée"];
type PersistenceState = "loading" | "synced" | "local";

export default function ContentProductionStudio() {
  const [projects, setProjects] = useState<ContentProductionProject[]>(() => [makeDefaultProductionProject()]);
  const [activeProjectId, setActiveProjectId] = useState("maison-renovee-verticale");
  const [selectedStageId, setSelectedStageId] = useState<ProductionStageId>("idea");
  const [selectedAssetId, setSelectedAssetId] = useState("asset-07");
  const [customNiches, setCustomNiches] = useState<string[]>([]);
  const [customTypes, setCustomTypes] = useState<string[]>([]);
  const [newLibraryValue, setNewLibraryValue] = useState("");
  const [libraryMode, setLibraryMode] = useState<"niches" | "types">("niches");
  const [draggedStageId, setDraggedStageId] = useState<ProductionStageId | null>(null);
  const [hydrated, setHydrated] = useState(false);
  const [persistenceState, setPersistenceState] = useState<PersistenceState>("loading");
  const [isSaving, setIsSaving] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void (async () => {
        let localProjects: ContentProductionProject[] = [];
        try {
          const storedProjects = window.localStorage.getItem(STORAGE_KEY);
          const storedNiches = window.localStorage.getItem(CUSTOM_NICHES_KEY);
          const storedTypes = window.localStorage.getItem(CUSTOM_TYPES_KEY);
          if (storedProjects) {
            const parsed = JSON.parse(storedProjects) as unknown;
            if (Array.isArray(parsed)) localProjects = parsed.flatMap((item) => {
              const project = parseContentProductionProject(item);
              return project ? [project] : [];
            });
          }
          if (localProjects.length && !cancelled) {
            setProjects(localProjects);
            setActiveProjectId(localProjects[0].projectId);
            setSelectedAssetId(localProjects[0].assets[0]?.id || "");
          }
          if (!cancelled) {
            setCustomNiches(readStoredStringArray(storedNiches));
            setCustomTypes(readStoredStringArray(storedTypes));
          }
        } catch {
          if (!cancelled) setNotice("La session locale n’a pas pu être restaurée. Le projet modèle reste disponible.");
        }

        try {
          const response = await fetch("/api/content-production/projects", { cache: "no-store" });
          if (!response.ok) throw new Error("API indisponible");
          const data = await response.json() as { projects?: unknown };
          const remoteProjects = Array.isArray(data.projects) ? data.projects.flatMap((item) => {
            const project = parseContentProductionProject(item);
            return project ? [project] : [];
          }) : [];
          if (remoteProjects.length && !cancelled) {
            const mergedProjects = mergeProjects(localProjects, remoteProjects);
            const nextActiveProjectId = mergedProjects.find((item) => item.projectId === "maison-renovee-verticale")?.projectId || mergedProjects[0].projectId;
            setProjects(mergedProjects);
            setActiveProjectId(nextActiveProjectId);
            setSelectedAssetId((current) => {
              const active = mergedProjects.find((item) => item.projectId === nextActiveProjectId);
              return active?.assets.some((asset) => asset.id === current) ? current : active?.assets[0]?.id || "";
            });
          }
          if (!cancelled) setPersistenceState("synced");
        } catch {
          if (!cancelled) setPersistenceState("local");
        } finally {
          if (!cancelled) setHydrated(true);
        }
      })();
    }, 0);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, []);

  useEffect(() => {
    if (!hydrated) return;
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(projects));
      window.localStorage.setItem(CUSTOM_NICHES_KEY, JSON.stringify(customNiches));
      window.localStorage.setItem(CUSTOM_TYPES_KEY, JSON.stringify(customTypes));
    } catch {
      // Private browsing and quota limits can disable localStorage; D1 remains the durable fallback.
    }
    if (persistenceState !== "synced") return;
    const currentProject = projects.find((item) => item.projectId === activeProjectId);
    if (!currentProject) return;
    const timer = window.setTimeout(() => {
      void fetch(`/api/content-production/projects/${encodeURIComponent(currentProject.projectId)}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ project: currentProject }),
      }).then((response) => {
        if (!response.ok) throw new Error("Sauvegarde indisponible");
      }).catch(() => setPersistenceState("local"));
    }, 450);
    return () => window.clearTimeout(timer);
  }, [activeProjectId, customNiches, customTypes, hydrated, persistenceState, projects]);

  const project = projects.find((item) => item.projectId === activeProjectId) ?? projects[0];
  const selectedStage = project.stages.find((stage) => stage.id === selectedStageId) ?? project.stages[0];
  const selectedAsset = project.assets.find((asset) => asset.id === selectedAssetId) ?? project.assets[0];
  const stageCompletion = useMemo(() => getStageCompletion(project), [project]);
  const completeCount = project.stages.filter((stage) => stage.done).length;
  const readyCount = project.stages.filter((stage) => stageCompletion[stage.id]).length;
  const promptCount = project.assets.filter((asset) => isDocumentedPrompt(asset.prompt)).length;
  const libraryNiches = [...new Set([...PRODUCTION_NICHES, ...nicheCandidates.map((niche) => niche.label), ...contentLibraryChannels.map((channel) => channel.label), ...customNiches])];
  const libraryTypes = [...new Set([...PRODUCTION_CONTENT_TYPES, ...customTypes])];

  function updateProject(patch: Partial<ContentProductionProject>) {
    setProjects((current) => current.map((item) => item.projectId === project.projectId ? reconcileProject({ ...item, ...patch, updatedAt: new Date().toISOString() }) : item));
    setNotice(null);
  }

  function updateStage(stageId: ProductionStageId, patch: Partial<ProductionStage>) {
    updateProject({ stages: project.stages.map((stage) => stage.id === stageId ? { ...stage, ...patch } : stage) });
  }

  function updateAsset(assetId: string, patch: Partial<ProductionAsset>) {
    updateProject({ assets: project.assets.map((asset) => {
      if (asset.id !== assetId) return asset;
      const traceabilityChanged = Object.keys(patch).some((key) => key !== "status");
      return { ...asset, ...patch, status: traceabilityChanged && patch.status === undefined && asset.status === "validée" ? "à vérifier" : patch.status ?? asset.status };
    }) });
  }

  function updateScene(sceneId: string, patch: Partial<ProductionScene>) {
    updateProject({ scenes: project.scenes.map((scene) => scene.id === sceneId ? { ...scene, ...patch } : scene) });
  }

  function addLibraryValue() {
    const value = newLibraryValue.trim();
    if (!value) return;
    if (libraryMode === "niches" && !libraryNiches.includes(value)) {
      setCustomNiches((current) => [...current, value]);
      updateProject({ niche: value });
    }
    if (libraryMode === "types" && !libraryTypes.includes(value)) {
      setCustomTypes((current) => [...current, value]);
      updateProject({ contentType: value });
    }
    setNewLibraryValue("");
  }

  function createProject() {
    const name = window.prompt("Nom du nouveau projet", "Nouveau projet vidéo");
    if (!name?.trim()) return;
    const next = cloneProductionProject(makeDefaultProductionProject());
    next.projectId = `${slugify(name)}-${Date.now()}`;
    next.title = name.trim();
    next.updatedAt = new Date().toISOString();
    setProjects((current) => [next, ...current]);
    setActiveProjectId(next.projectId);
    setSelectedStageId("idea");
    setSelectedAssetId(next.assets[0]?.id || "");
    setNotice("Nouveau projet créé. Il sera synchronisé automatiquement.");
  }

  function resetProject() {
    if (!window.confirm("Revenir au projet modèle et perdre les modifications locales de ce projet ?")) return;
    const reset = makeDefaultProductionProject();
    setProjects((current) => current.map((item) => item.projectId === project.projectId ? { ...reset, projectId: item.projectId, title: item.projectId === "maison-renovee-verticale" ? reset.title : item.title } : item));
    setSelectedStageId("idea");
    setSelectedAssetId("asset-07");
    setNotice("Le projet a été réinitialisé.");
  }

  function reorderStages(targetId: ProductionStageId) {
    if (!draggedStageId || draggedStageId === targetId) return;
    const from = project.stages.findIndex((stage) => stage.id === draggedStageId);
    const to = project.stages.findIndex((stage) => stage.id === targetId);
    if (from < 0 || to < 0) return;
    const reordered = [...project.stages];
    const [moved] = reordered.splice(from, 1);
    reordered.splice(to, 0, moved);
    updateProject({ stages: reordered });
    setDraggedStageId(null);
    setNotice("Ordre du canvas enregistré dans le projet.");
  }

  function validateStage() {
    if (selectedStage.done) {
      updateStage(selectedStage.id, { done: false, humanValidated: false, status: statusForStage(selectedStage.id) });
      setNotice("Étape remise en contrôle.");
      return;
    }
    if (!stageCompletion[selectedStage.id]) {
      setNotice("Complète les éléments obligatoires dans l’inspecteur avant de valider cette étape.");
      return;
    }
    updateStage(selectedStage.id, { done: true, humanValidated: selectedStage.humanGate, status: statusAfterValidation(selectedStage.id) });
    setNotice(selectedStage.humanGate ? "Validation humaine enregistrée. Tu peux passer à l’étape suivante." : "Étape validée.");
  }

  function downloadPack(extension: "json" | "md") {
    const content = extension === "json" ? JSON.stringify(project, null, 2) : projectToMarkdown(project);
    const blob = new Blob([content], { type: extension === "json" ? "application/json;charset=utf-8" : "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `${project.projectId}.${extension}`;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    setNotice(`Export ${extension.toUpperCase()} préparé localement.`);
  }

  async function copyCurrentPrompt() {
    if (!selectedAsset) return;
    try {
      await navigator.clipboard.writeText(selectedAsset.prompt);
      setCopied(true);
      setNotice(`Prompt de ${selectedAsset.fileName} copié pour un transfert manuel.`);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setNotice("La copie automatique est indisponible. Sélectionne le prompt dans l’inspecteur.");
    }
  }

  async function saveNow() {
    setIsSaving(true);
    try {
      const response = await fetch(`/api/content-production/projects/${encodeURIComponent(project.projectId)}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ project }),
      });
      if (!response.ok) throw new Error("Sauvegarde indisponible");
      setPersistenceState("synced");
      setNotice("Projet sauvegardé dans D1.");
    } catch {
      setPersistenceState("local");
      setNotice("D1 est indisponible : le projet reste conservé localement dans ce navigateur.");
    } finally {
      setIsSaving(false);
    }
  }

  if (!project || !selectedStage) return null;

  return <section className="production-studio">
    <header className="production-hero">
      <div>
        <p className="production-eyebrow">CONTENT PRODUCTION STUDIO · V2</p>
        <h1>Du premier angle à la publication.</h1>
        <p className="production-lede">Un seul parcours pour décider, écrire, générer, vérifier puis monter. Chaque bloc reste manipulable, traçable et soumis à une validation humaine avant le passage important.</p>
      </div>
      <div className="production-hero-actions">
        <label className="production-project-picker">PROJET ACTIF
          <select value={project.projectId} onChange={(event) => { const nextProject = projects.find((item) => item.projectId === event.target.value); setActiveProjectId(event.target.value); setSelectedStageId("idea"); setSelectedAssetId(nextProject?.assets[0]?.id || ""); }} aria-label="Projet actif">
            {projects.map((item) => <option key={item.projectId} value={item.projectId}>{item.title}</option>)}
          </select>
        </label>
        <div className="production-hero-action-row"><button className="production-button production-button-outline" type="button" onClick={() => void saveNow()} disabled={isSaving}>{isSaving ? "Sauvegarde…" : "Sauvegarder"}</button><button className="production-button production-button-dark" type="button" onClick={createProject}>+ Nouveau projet</button></div>
      </div>
    </header>

    <div className="production-rule"><span className="production-rule-mark">0 €</span><p><strong>Local d’abord, sauvegarde durable ensuite.</strong> Les images restent dans le projet. Vibes et CapCut sont des passages manuels : aucun abonnement, aucune automatisation de clics.</p><span className="production-local-badge">{persistenceState === "synced" ? "● D1 SYNCHRONISÉ" : persistenceState === "loading" ? "● SYNCHRONISATION…" : "● MODE LOCAL"}</span></div>

    <div className="production-metrics" aria-label="Résumé du projet">
      <Metric value={`${completeCount}/${project.stages.length}`} label="étapes validées" tone="lime" />
      <Metric value={`${readyCount}`} label="prêtes à valider" tone="violet" />
      <Metric value={`${project.assets.length}`} label="assets enregistrés" tone="blue" />
      <Metric value={`${promptCount}/${project.assets.length}`} label="prompts documentés" tone="peach" />
    </div>

    <div className="production-layout">
      <aside className="production-library" aria-label="Bibliothèque éditoriale">
        <div className="production-panel-heading"><div><span className="production-kicker">BIBLIOTHÈQUE</span><h2>Référentiels</h2></div><span className="production-count">extensible</span></div>
        <div className="production-library-tabs"><button type="button" className={libraryMode === "niches" ? "active" : ""} onClick={() => setLibraryMode("niches")}>Niches</button><button type="button" className={libraryMode === "types" ? "active" : ""} onClick={() => setLibraryMode("types")}>Types</button></div>
        <div className="production-library-list">{(libraryMode === "niches" ? libraryNiches : libraryTypes).map((value) => <button key={value} type="button" className={(libraryMode === "niches" ? project.niche : project.contentType) === value ? "selected" : ""} onClick={() => updateProject(libraryMode === "niches" ? { niche: value } : { contentType: value })}><span>{libraryMode === "niches" ? "◈" : "◇"}</span>{value}</button>)}</div>
        <div className="production-library-add"><input value={newLibraryValue} onChange={(event) => setNewLibraryValue(event.target.value)} onKeyDown={(event) => { if (event.key === "Enter") addLibraryValue(); }} placeholder={libraryMode === "niches" ? "Ajouter une niche…" : "Ajouter un type…"} aria-label={libraryMode === "niches" ? "Ajouter une niche" : "Ajouter un type"} /><button type="button" onClick={addLibraryValue}>+</button></div>
        <div className="production-library-source"><span className="production-kicker">SOURCES EXISTANTES</span><strong>5 niches · 60 idées</strong><small>La bibliothèque actuelle alimente les choix du projet. La rénovation est maintenant une piste de production complète.</small></div>
        <div className="production-library-footer"><span>▣</span><p><strong>{persistenceState === "synced" ? "Registre D1" : "Registre local"}</strong><small>{persistenceState === "synced" ? "Les projets sont synchronisés pour ce compte." : "Les modifications restent conservées dans ce navigateur."}</small></p></div>
      </aside>

      <section className="production-canvas-column" aria-label="Canvas de production">
        <div className="production-canvas-toolbar"><div><span className="production-kicker">CANVAS DE PRODUCTION</span><h2>Maison rénovée · parcours vertical</h2></div><div className="production-toolbar-actions"><span>{readyCount} blocs prêts</span><button type="button" onClick={resetProject}>Réinitialiser</button><button type="button" className="production-button production-button-violet" onClick={() => downloadPack("json")}>Exporter .json</button></div></div>
        <div className="production-canvas-note"><span>↕</span><p><strong>Clique un bloc</strong> pour l’inspecter. Glisse-le sur un autre bloc pour modifier l’ordre du parcours. Les connexions suivent le nouvel ordre.</p><span className="production-canvas-note-key"><i className="ready" /> prêt <i className="blocked" /> à compléter</span></div>
        <div className="production-canvas">
          {project.stages.map((stage, index) => <div key={stage.id} className="production-stage-wrap" onDragOver={(event) => event.preventDefault()} onDrop={() => reorderStages(stage.id)}>
            {index > 0 ? <div className="production-connector" aria-hidden="true"><span>↓</span></div> : null}
            <button type="button" draggable onDragStart={() => setDraggedStageId(stage.id)} onDragEnd={() => setDraggedStageId(null)} onClick={() => setSelectedStageId(stage.id)} className={`production-stage ${selectedStage.id === stage.id ? "selected" : ""} ${stage.done ? "done" : ""} ${stageCompletion[stage.id] ? "ready" : "incomplete"}`}>
              <span className="production-stage-index">{String(index + 1).padStart(2, "0")}</span><span className="production-stage-copy"><strong>{stage.label}</strong><small>{stage.description}</small></span><span className={`production-stage-status ${stage.done ? "done" : stageCompletion[stage.id] ? "ready" : "incomplete"}`}>{stage.done ? "✓" : stageCompletion[stage.id] ? "●" : "○"} {stage.done ? "validé" : STATUS_LABELS[stage.status]}</span><span className="production-stage-grip" aria-hidden="true">⠿</span>
            </button>
          </div>)}
        </div>
        <div className="production-canvas-footer"><span><strong>Flux manuel :</strong> Vibes → voix/sous-titres → CapCut</span><button type="button" onClick={() => downloadPack("md")}>Télécharger le pack .md →</button></div>
      </section>

      <aside className="production-inspector" aria-label="Inspecteur de production">
        <Inspector
          project={project}
          stage={selectedStage}
          asset={selectedAsset}
           stageReady={stageCompletion[selectedStage.id]}
          nicheOptions={libraryNiches}
          contentTypeOptions={libraryTypes}
           copied={copied}
          onProjectUpdate={updateProject}
          onAssetUpdate={updateAsset}
          onSceneUpdate={updateScene}
          onAssetSelect={(assetId) => { setSelectedAssetId(assetId); setSelectedStageId("prompts"); }}
          onCopyPrompt={copyCurrentPrompt}
          onValidate={validateStage}
          onOpenExternal={(destination) => { window.open(destination, "_blank", "noopener,noreferrer"); setNotice("Passage externe ouvert manuellement dans un nouvel onglet."); }}
        />
      </aside>
    </div>

    {notice ? <div className="production-notice" role="status"><span>i</span><p>{notice}</p><button type="button" onClick={() => setNotice(null)} aria-label="Fermer le message">×</button></div> : null}
  </section>;
}

function Inspector({ project, stage, asset, stageReady, nicheOptions, contentTypeOptions, copied, onProjectUpdate, onAssetUpdate, onSceneUpdate, onAssetSelect, onCopyPrompt, onValidate, onOpenExternal }: {
  project: ContentProductionProject;
  stage: ProductionStage;
  asset?: ProductionAsset;
  stageReady: boolean;
  nicheOptions: string[];
  contentTypeOptions: string[];
  copied: boolean;
  onProjectUpdate: (patch: Partial<ContentProductionProject>) => void;
  onAssetUpdate: (assetId: string, patch: Partial<ProductionAsset>) => void;
  onSceneUpdate: (sceneId: string, patch: Partial<ProductionScene>) => void;
  onAssetSelect: (assetId: string) => void;
  onCopyPrompt: () => void;
  onValidate: () => void;
  onOpenExternal: (destination: string) => void;
}) {
  return <div className="production-inspector-inner">
    <div className="production-inspector-heading"><div><span className="production-kicker">INSPECTEUR · {String(stage.id).toUpperCase()}</span><h2>{stage.label}</h2></div><span className={`production-inspector-state ${stage.done ? "done" : stageReady ? "ready" : "incomplete"}`}>{stage.done ? "VALIDÉ" : stageReady ? "PRÊT" : "À COMPLÉTER"}</span></div>
    <p className="production-inspector-description">{stage.description} {stage.humanGate ? "Cette étape demande une validation humaine." : "Les champs obligatoires déterminent sa disponibilité."}</p>

    {stage.id === "idea" ? <IdeaInspector project={project} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "niche" ? <NicheInspector project={project} options={nicheOptions} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "type" ? <TypeInspector project={project} options={contentTypeOptions} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "rights" ? <RightsInspector project={project} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "brief" ? <BriefInspector project={project} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "script" ? <ScriptInspector project={project} onUpdate={onProjectUpdate} onSceneUpdate={onSceneUpdate} /> : null}
    {stage.id === "prompts" ? <PromptsInspector project={project} asset={asset} onAssetUpdate={onAssetUpdate} onAssetSelect={onAssetSelect} onCopyPrompt={onCopyPrompt} copied={copied} /> : null}
    {stage.id === "images" ? <ImagesInspector project={project} onAssetSelect={onAssetSelect} /> : null}
    {stage.id === "animation" ? <AnimationInspector project={project} onUpdate={onProjectUpdate} onOpenExternal={onOpenExternal} /> : null}
    {stage.id === "voice" ? <VoiceInspector project={project} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "capcut" ? <CapcutInspector project={project} onUpdate={onProjectUpdate} onOpenExternal={onOpenExternal} /> : null}
    {stage.id === "quality" ? <QualityInspector project={project} onUpdate={onProjectUpdate} /> : null}
    {stage.id === "publication" ? <PublicationInspector project={project} onUpdate={onProjectUpdate} /> : null}

    <div className="production-inspector-gate"><div><strong>{stage.humanGate ? "Validation humaine" : "Passage d’étape"}</strong><small>{stage.done ? "Cette étape est verrouillée comme validée. Tu peux la remettre en contrôle." : stageReady ? "Les éléments obligatoires sont remplis." : "Complète les éléments obligatoires pour activer la validation."}</small></div><button className="production-button production-button-dark" type="button" onClick={onValidate} disabled={!stageReady && !stage.done}>{stage.done ? "Remettre en contrôle" : stage.humanGate ? "Valider humainement" : "Valider l’étape"}<span>→</span></button></div>
  </div>;
}

function IdeaInspector({ project, onUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><Field label="Titre de travail" value={project.title} onChange={(value) => onUpdate({ title: value })} /><Field label="Angle / idée" value={project.promise} onChange={(value) => onUpdate({ promise: value })} multiline note="Le titre peut évoluer ; l’angle doit rester compréhensible en une phrase." /></div>;
}

function NicheInspector({ project, options, onUpdate }: { project: ContentProductionProject; options: string[]; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><SelectField label="Niche" value={project.niche} options={options} onChange={(value) => onUpdate({ niche: value })} /><Field label="Ligne éditoriale" value={project.editorialLine} onChange={(value) => onUpdate({ editorialLine: value })} note="Ex. bricolage et artisanat, IA pratique, projet numérique…" /><SelectField label="Rôle" value={project.role} options={["cœur", "adjacent", "expérimentation"]} onChange={(value) => onUpdate({ role: value as ProductionRole })} /></div>;
}

function TypeInspector({ project, options, onUpdate }: { project: ContentProductionProject; options: string[]; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><SelectField label="Type de contenu" value={project.contentType} options={options} onChange={(value) => onUpdate({ contentType: value })} /><SelectField label="Format" value={project.format} options={PRODUCTION_FORMATS} onChange={(value) => onUpdate({ format: value })} /><Field label="Style de production" value={project.style} onChange={(value) => onUpdate({ style: value })} /></div>;
}

function RightsInspector({ project, onUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><Field label="Référence / provenance" value={project.referenceUrl} onChange={(value) => onUpdate({ referenceUrl: value })} note="URL, note de recherche ou mention explicite d’une création originale." /><SelectField label="Statut des droits" value={project.rights} options={Object.keys(RIGHTS_LABELS) as RightsChoice[]} optionLabels={RIGHTS_LABELS} onChange={(value) => onUpdate({ rights: value as RightsChoice })} /><Field label="Preuve ou note de licence" value={project.rightsNote} onChange={(value) => onUpdate({ rightsNote: value })} multiline /></div>;
}

function BriefInspector({ project, onUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><Field label="Public cible" value={project.audience} onChange={(value) => onUpdate({ audience: value })} multiline /><Field label="Promesse" value={project.promise} onChange={(value) => onUpdate({ promise: value })} multiline note="Ce que le spectateur doit comprendre ou ressentir après la vidéo." /></div>;
}

function ScriptInspector({ project, onUpdate, onSceneUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void; onSceneUpdate: (sceneId: string, patch: Partial<ProductionScene>) => void }) {
  return <div className="production-inspector-fields"><Field label="Script de travail" value={project.script} onChange={(value) => onUpdate({ script: value })} multiline /><Field label="Storyboard / structure" value={project.storyboardNote} onChange={(value) => onUpdate({ storyboardNote: value })} multiline note="Les fonctions de scène servent à raccorder image, narration et montage." /><div className="production-mini-scenes"><span className="production-field-label">SCÈNES</span>{project.scenes.map((scene) => <label key={scene.id}><span>{String(scene.order).padStart(2, "0")}</span><input value={scene.title} onChange={(event) => onSceneUpdate(scene.id, { title: event.target.value })} /><em>{scene.function}</em></label>)}</div></div>;
}

function PromptsInspector({ project, asset, onAssetUpdate, onAssetSelect, onCopyPrompt, copied }: { project: ContentProductionProject; asset?: ProductionAsset; onAssetUpdate: (assetId: string, patch: Partial<ProductionAsset>) => void; onAssetSelect: (assetId: string) => void; onCopyPrompt: () => void; copied: boolean }) {
  const scene = project.scenes.find((item) => item.id === asset?.sceneId);
  return <div className="production-inspector-fields"><div className="production-asset-tabs" aria-label="Assets à documenter">{project.assets.map((item) => <button key={item.id} type="button" className={item.id === asset?.id ? "active" : ""} onClick={() => onAssetSelect(item.id)}><span>{item.fileName.replace(".png", "")}</span><small>{item.status}</small></button>)}</div>{asset ? <><div className="production-asset-preview"><Image src={asset.src} alt={`Aperçu de ${asset.fileName}`} width={76} height={100} /><div><strong>{asset.fileName}</strong><small>{scene?.title || "Scène non liée"} · {asset.version}</small></div></div><Field label="Scène liée" value={scene?.title || ""} onChange={() => undefined} readOnly /><Field label="Prompt complet utilisé" value={asset.prompt} onChange={(value) => onAssetUpdate(asset.id, { prompt: value, status: isDocumentedPrompt(value) ? "à vérifier" : "à documenter" })} multiline note="Ne renseigne “validée” qu’après avoir retrouvé le prompt exact et vérifié le résultat." /><div className="production-inline-fields"><Field label="Version" value={asset.version} onChange={(value) => onAssetUpdate(asset.id, { version: value })} /><SelectField label="Statut" value={asset.status} options={ASSET_STATUS_OPTIONS} onChange={(value) => onAssetUpdate(asset.id, { status: value as AssetStatus })} /></div><Field label="Générateur" value={asset.generator} onChange={(value) => onAssetUpdate(asset.id, { generator: value })} /><Field label="Image de référence" value={asset.referenceAssetId} onChange={(value) => onAssetUpdate(asset.id, { referenceAssetId: value })} /><button className="production-button production-button-outline production-wide-button" type="button" onClick={onCopyPrompt}>{copied ? "Prompt copié ✓" : "Copier pour Vibes"}</button></> : <EmptyInspector label="Aucun asset sélectionné." />}</div>;
}

function ImagesInspector({ project, onAssetSelect }: { project: ContentProductionProject; onAssetSelect: (assetId: string) => void }) {
  return <div className="production-inspector-fields"><p className="production-inspector-callout"><strong>{project.assets.length} images dans le registre.</strong> La génération est terminée, mais la validation demande une vérification humaine de la cohérence et de la provenance.</p><div className="production-image-list">{project.assets.map((asset) => <button type="button" key={asset.id} onClick={() => onAssetSelect(asset.id)}><Image src={asset.src} alt={`Aperçu de ${asset.fileName}`} width={70} height={90} /><span><strong>{asset.fileName}</strong><small>{asset.status} · {asset.version}</small></span><i>→</i></button>)}</div></div>;
}

function AnimationInspector({ project, onUpdate, onOpenExternal }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void; onOpenExternal: (destination: string) => void }) {
  return <div className="production-inspector-fields"><Field label="Plan d’animation manuelle" value={project.animationNote} onChange={(value) => onUpdate({ animationNote: value })} multiline note="Les clips image-vers-vidéo seront générés quelques secondes à la fois, sans automatiser Vibes." /><div className="production-external-card"><span>VIBES · PASSAGE MANUEL</span><strong>Transférer les images validées</strong><small>Ouvre Vibes dans un onglet séparé. Copie ensuite chaque prompt depuis le registre.</small><button type="button" onClick={() => onOpenExternal("https://vibes.ai/")}>Ouvrir Vibes ↗</button></div></div>;
}

function VoiceInspector({ project, onUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><Field label="Voix et sous-titres" value={project.voiceNote} onChange={(value) => onUpdate({ voiceNote: value })} multiline /><div className="production-todo-list"><span className="production-field-label">À RELIRE AVANT MONTAGE</span>{PRODUCTION_VOICE_CHECKS.map((label) => <label key={label}><input type="checkbox" checked={Boolean(project.voiceChecks[label])} onChange={(event) => onUpdate({ voiceChecks: { ...project.voiceChecks, [label]: event.target.checked } })} /> <span>{label}</span></label>)}</div></div>;
}

function CapcutInspector({ project, onUpdate, onOpenExternal }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void; onOpenExternal: (destination: string) => void }) {
  return <div className="production-inspector-fields"><Field label="Plan de montage CapCut" value={project.capcutNote} onChange={(value) => onUpdate({ capcutNote: value })} multiline /><div className="production-external-card capcut"><span>CAPCUT · MONTAGE FINAL</span><strong>Assembler manuellement le 9:16</strong><small>Le canvas fournit le pack ; le montage, les transitions et l’export restent dans CapCut.</small><button type="button" onClick={() => onOpenExternal("https://www.capcut.com/")}>Ouvrir CapCut ↗</button></div></div>;
}

function QualityInspector({ project, onUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><p className="production-inspector-callout"><strong>Contrôle avant publication.</strong> Chaque case doit être confirmée par une relecture humaine du fichier final.</p><div className="production-todo-list production-quality-list">{Object.entries(project.qualityChecks).map(([label, checked]) => <label key={label}><input type="checkbox" checked={checked} onChange={(event) => onUpdate({ qualityChecks: { ...project.qualityChecks, [label]: event.target.checked } })} /> <span>{label}</span></label>)}</div></div>;
}

function PublicationInspector({ project, onUpdate }: { project: ContentProductionProject; onUpdate: (patch: Partial<ContentProductionProject>) => void }) {
  return <div className="production-inspector-fields"><Field label="Canal de publication" value={project.publicationChannel} onChange={(value) => onUpdate({ publicationChannel: value })} /><Field label="Note de publication" value={project.publicationNote} onChange={(value) => onUpdate({ publicationNote: value })} multiline note="Publication manuelle après contrôle qualité. Aucun envoi automatique." /></div>;
}

function Field({ label, value, onChange, multiline = false, note, readOnly = false }: { label: string; value: string; onChange: (value: string) => void; multiline?: boolean; note?: string; readOnly?: boolean }) {
  return <label className="production-field"><span>{label}</span>{multiline ? <textarea value={value} onChange={(event) => onChange(event.target.value)} readOnly={readOnly} rows={4} /> : <input value={value} onChange={(event) => onChange(event.target.value)} readOnly={readOnly} />}{note ? <small>{note}</small> : null}</label>;
}

function SelectField<T extends string>({ label, value, options, onChange, optionLabels }: { label: string; value: T; options: readonly T[]; onChange: (value: T) => void; optionLabels?: Record<T, string> }) {
  return <label className="production-field"><span>{label}</span><select value={value} onChange={(event) => onChange(event.target.value as T)}>{options.map((option) => <option key={option} value={option}>{optionLabels?.[option] || option}</option>)}</select></label>;
}

function EmptyInspector({ label }: { label: string }) {
  return <div className="production-empty-inspector"><span>◇</span><p>{label}</p></div>;
}

function Metric({ value, label, tone }: { value: string; label: string; tone: string }) {
  return <div className={`production-metric ${tone}`}><strong>{value}</strong><span>{label}</span></div>;
}

function getStageCompletion(project: ContentProductionProject): Record<ProductionStageId, boolean> {
  const promptsReady = project.assets.length > 0 && project.assets.every((asset) => isDocumentedPrompt(asset.prompt) && Boolean(asset.fileName.trim() && asset.sceneId.trim() && asset.generator.trim() && asset.promptType.trim() && asset.version.trim()) && project.scenes.some((scene) => scene.id === asset.sceneId));
  const qualityReady = Object.values(project.qualityChecks).every(Boolean);
  return {
    idea: Boolean(project.title.trim()),
    niche: Boolean(project.niche.trim() && project.editorialLine.trim()),
    type: Boolean(project.contentType.trim() && project.format.trim()),
    rights: Boolean(project.referenceUrl.trim() && project.rightsNote.trim() && project.rights !== "unknown" && project.rights !== "permission-pending"),
    brief: Boolean(project.audience.trim() && project.promise.trim()),
    script: Boolean(project.script.trim() && project.storyboardNote.trim() && project.scenes.length > 0 && project.scenes.every((scene) => scene.title.trim() && scene.function.trim() && scene.visual.trim() && scene.duration.trim())),
    prompts: promptsReady,
    images: project.assets.length > 0 && project.assets.every((asset) => asset.status === "validée"),
    animation: Boolean(project.animationNote.trim()),
    voice: Boolean(project.voiceNote.trim()) && PRODUCTION_VOICE_CHECKS.every((label) => project.voiceChecks[label]),
    capcut: Boolean(project.capcutNote.trim()),
    quality: qualityReady,
    publication: Boolean(project.publicationChannel.trim() && project.publicationNote.trim()),
  };
}

function isDocumentedPrompt(prompt: string) {
  const normalized = prompt.trim().toLocaleLowerCase();
  return Boolean(normalized) && !normalized.includes("prompt exact non enregistré") && !normalized.includes("à documenter avant");
}

function readStoredStringArray(value: string | null): string[] {
  if (!value) return [];
  try {
    const parsed = JSON.parse(value) as unknown;
    return Array.isArray(parsed) ? parsed.filter((item): item is string => typeof item === "string" && item.trim().length > 0) : [];
  } catch {
    return [];
  }
}

function mergeProjects(localProjects: ContentProductionProject[], remoteProjects: ContentProductionProject[]): ContentProductionProject[] {
  const merged = new Map(remoteProjects.map((project) => [project.projectId, project]));
  for (const local of localProjects) {
    const remote = merged.get(local.projectId);
    if (!remote || projectTimestamp(local) > projectTimestamp(remote)) merged.set(local.projectId, local);
  }
  return [...merged.values()].sort((left, right) => projectTimestamp(right) - projectTimestamp(left));
}

function projectTimestamp(project: ContentProductionProject): number {
  const timestamp = Date.parse(project.updatedAt);
  return Number.isFinite(timestamp) ? timestamp : 0;
}

function statusForStage(stageId: ProductionStageId): ProductionStage["status"] {
  if (stageId === "idea") return "idee";
  if (stageId === "brief") return "brief";
  if (stageId === "images") return "genere";
  return "a-verifier";
}

function statusAfterValidation(stageId: ProductionStageId): ProductionStage["status"] {
  if (stageId === "publication") return "publie";
  if (stageId === "capcut") return "monte";
  return "valide";
}

function reconcileProject(project: ContentProductionProject): ContentProductionProject {
  const completion = getStageCompletion(project);
  return {
    ...project,
    stages: project.stages.map((stage) => stage.done && !completion[stage.id]
      ? { ...stage, done: false, humanValidated: false, status: statusForStage(stage.id) }
      : stage),
  };
}

function slugify(value: string) {
  return value.toLocaleLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 42) || "projet-video";
}

function projectToMarkdown(project: ContentProductionProject) {
  const stageLines = project.stages.map((stage, index) => `${index + 1}. [${stage.done ? "x" : " "}] ${stage.label} — ${stage.done ? "validé" : STATUS_LABELS[stage.status]}`).join("\n");
  const sceneLines = project.scenes.map((scene) => `| ${scene.order} | ${scene.title} | ${scene.function} | ${scene.duration} |`).join("\n");
  const assetLines = project.assets.map((asset) => `- [${asset.status === "validée" ? "x" : " "}] ${asset.fileName} · ${asset.sceneId} · ${asset.generator} · ${asset.version}\n  - Prompt : ${asset.prompt}\n  - Référence : ${asset.referenceAssetId || "aucune"}`).join("\n");
  const voiceCheckLines = PRODUCTION_VOICE_CHECKS.map((label) => `- [${project.voiceChecks[label] ? "x" : " "}] ${label}`).join("\n");
  return `# Content Production Studio — ${project.title}\n\n> Projet : ${project.projectId}\n> Format : ${project.format}\n> Mise à jour : ${project.updatedAt}\n\n## Classification\n\n- Niche : ${project.niche}\n- Ligne éditoriale : ${project.editorialLine}\n- Rôle : ${project.role}\n- Type : ${project.contentType}\n- Style : ${project.style}\n- Public : ${project.audience}\n- Promesse : ${project.promise}\n\n## Référence et droits\n\n- Provenance : ${project.referenceUrl}\n- Statut : ${RIGHTS_LABELS[project.rights]}\n- Note : ${project.rightsNote}\n\n## Parcours\n\n${stageLines}\n\n## Script\n\n${project.script}\n\n## Storyboard\n\n${project.storyboardNote}\n\n| # | Scène | Fonction | Durée |\n| --- | --- | --- | --- |\n${sceneLines}\n\n## Registre assets / prompts\n\n${assetLines}\n\n## Passages manuels\n\n- Vibes : ${project.animationNote}\n- Voix et sous-titres : ${project.voiceNote}\n${voiceCheckLines}\n- CapCut : ${project.capcutNote}\n- Publication : ${project.publicationChannel} — ${project.publicationNote}\n`;
}
