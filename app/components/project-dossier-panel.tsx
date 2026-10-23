"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import styles from "./project-dossier-panel.module.css";

type DossierSummary = { folderId: string; title: string; contentType?: string; projectId?: string; draftId?: string };
type DossierFile = "Info.md" | "plan.md" | "Prompts.md" | "users.md";
type PromptFile = { fileName: string; title: string; content: string; kind: "guide" | "scene" };
type PromptStage = PromptFile & { prompts: PromptCard[] };
type DossierResponse = { folderId: string; title: string; contentType?: string; files: Record<DossierFile, string>; promptFiles: PromptFile[]; usersSha256: string; error?: string };
type PromptCard = { title: string; context: string; prompt: string };
type PlanStep = { number: string; title: string; criterion: string; status: string };
const PROJECT_DOSSIER_API = "/api/project-dossiers";

const FILES: Array<{ id: DossierFile; label: string }> = [
  { id: "plan.md", label: "Étapes" },
  { id: "Prompts.md", label: "Prompts Flow" },
  { id: "Info.md", label: "Informations" },
  { id: "users.md", label: "Mes remarques" },
];

const UNCLASSIFIED_TYPE_LABEL = "Non classés";

type ProjectGroup = { label: string; projects: DossierSummary[] };

// Vue calculée : le type ne déplace aucun dossier, il ordonne seulement la liste.
function groupByType(projects: DossierSummary[]): ProjectGroup[] {
  const groups = new Map<string, DossierSummary[]>();
  for (const project of projects) {
    const label = project.contentType?.trim() || UNCLASSIFIED_TYPE_LABEL;
    groups.set(label, [...(groups.get(label) || []), project]);
  }
  return [...groups.entries()]
    .map(([label, items]) => ({ label, projects: items }))
    .sort((left, right) => {
      if (left.label === UNCLASSIFIED_TYPE_LABEL) return 1;
      if (right.label === UNCLASSIFIED_TYPE_LABEL) return -1;
      return left.label.localeCompare(right.label, "fr");
    });
}

function parsePromptCards(markdown: string): PromptCard[] {
  const cards: PromptCard[] = [];
  const sections = markdown.matchAll(/^###\s+(.+?)\s*\r?\n([\s\S]*?)(?=^###\s+|(?![\s\S]))/gm);
  for (const section of sections) {
    const code = section[2].match(/```[^\r\n]*\r?\n([\s\S]*?)\r?\n```/);
    if (!code?.[1]?.trim()) continue;
    const context = section[2].slice(0, code.index).replace(/\n{3,}/g, "\n\n").trim();
    cards.push({ title: section[1].trim(), context, prompt: code[1].trim() });
  }
  return cards;
}

function parsePlanSteps(markdown: string): PlanStep[] {
  return markdown.split(/\r?\n/)
    .filter((line) => /^\|\s*\d+\s*\|/.test(line))
    .map((line) => {
      const cells = line.split("|").slice(1, -1).map((cell) => cell.trim());
      return cells.length >= 4 ? {
        number: cells[0],
        title: cells[1],
        criterion: cells[2],
        status: cells[3].replace(/^\*\*|\*\*$/g, ""),
      } : null;
    })
    .filter((step): step is PlanStep => Boolean(step));
}

async function copyText(value: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(value);
    return;
  }
  throw new Error("La copie n’est pas disponible dans ce navigateur. Télécharge le fichier Markdown.");
}

function downloadText(fileName: string, value: string): void {
  const url = URL.createObjectURL(new Blob([value], { type: "text/markdown;charset=utf-8" }));
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = fileName;
  anchor.click();
  URL.revokeObjectURL(url);
}

type ProjectDossierPanelProps = {
  projectId?: string;
  projectSelectionControlled?: boolean;
};

const USER_DRAFT_STORAGE_PREFIX = "track-content:project-dossier-users-draft:";

type StoredUserDraft = { content: string; baseSha256: string };

function readStoredUserDraft(folderId: string): StoredUserDraft | null {
  try {
    const raw = window.sessionStorage.getItem(USER_DRAFT_STORAGE_PREFIX + encodeURIComponent(folderId));
    if (!raw) return null;
    const value = JSON.parse(raw) as Partial<StoredUserDraft>;
    return typeof value.content === "string" && typeof value.baseSha256 === "string"
      ? { content: value.content, baseSha256: value.baseSha256 }
      : null;
  } catch {
    return null;
  }
}

function writeStoredUserDraft(folderId: string, draft: StoredUserDraft | null): void {
  try {
    const key = USER_DRAFT_STORAGE_PREFIX + encodeURIComponent(folderId);
    if (draft) window.sessionStorage.setItem(key, JSON.stringify(draft));
    else window.sessionStorage.removeItem(key);
  } catch {
    // The editor still keeps the draft in memory when browser storage is unavailable.
  }
}

export default function ProjectDossierPanel({ projectId = "", projectSelectionControlled = false }: ProjectDossierPanelProps) {
  const [projects, setProjects] = useState<DossierSummary[]>([]);
  const [selectedId, setSelectedId] = useState("");
  const [activeFile, setActiveFile] = useState<DossierFile>("plan.md");
  const [dossier, setDossier] = useState<DossierResponse | null>(null);
  const [usersDraft, setUsersDraft] = useState("");
  const [savedUsersContent, setSavedUsersContent] = useState("");
  const [usersSha256, setUsersSha256] = useState("");
  const [conflict, setConflict] = useState<{ content: string; sha256: string } | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [groupBy, setGroupBy] = useState<"none" | "type">("type");

  const loadList = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      const response = await fetch(PROJECT_DOSSIER_API, { cache: "no-store" });
      const body = await response.json() as { projects?: DossierSummary[]; error?: string };
      if (!response.ok) throw new Error(body.error || "Liste des dossiers indisponible.");
      const next = projectSelectionControlled
        ? (body.projects || []).filter((item) => Boolean(projectId) && item.projectId === projectId)
        : body.projects || [];
      setProjects(next);
      setSelectedId((current) => next.some((item) => item.folderId === current) ? current : next[0]?.folderId || "");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Liste des dossiers indisponible.");
    } finally {
      setLoading(false);
    }
  }, [projectId, projectSelectionControlled]);

  useEffect(() => {
    const timer = window.setTimeout(() => void loadList(), 0);
    return () => window.clearTimeout(timer);
  }, [loadList]);

  useEffect(() => {
    let cancelled = false;
    const timer = window.setTimeout(() => {
      if (cancelled) return;
      if (!selectedId) {
        setDossier(null);
        return;
      }
      setLoading(true);
      setError("");
      setNotice("");
      setConflict(null);
      void fetch(`${PROJECT_DOSSIER_API}/${encodeURIComponent(selectedId)}`, { cache: "no-store" })
        .then(async (response) => {
          const body = await response.json() as DossierResponse;
          if (!response.ok) throw new Error(body.error || "Lecture du dossier impossible.");
          return body;
        })
        .then((body) => {
          if (cancelled) return;
          const storedDraft = readStoredUserDraft(selectedId);
          const remoteUsers = body.files["users.md"] || "";
          const restoreDraft = storedDraft && storedDraft.content !== remoteUsers;
          setDossier(body);
          setUsersDraft(restoreDraft ? storedDraft.content : remoteUsers);
          setSavedUsersContent(remoteUsers);
          setUsersSha256(body.usersSha256);
          setConflict(restoreDraft && storedDraft.baseSha256 !== body.usersSha256
            ? { content: remoteUsers, sha256: body.usersSha256 }
            : null);
          if (storedDraft && !restoreDraft) writeStoredUserDraft(selectedId, null);
        })
        .catch((cause) => {
          if (!cancelled) setError(cause instanceof Error ? cause.message : "Lecture du dossier impossible.");
        })
        .finally(() => { if (!cancelled) setLoading(false); });
    }, 0);
    return () => { cancelled = true; window.clearTimeout(timer); };
  }, [selectedId]);

  const content = dossier?.files[activeFile] || "";
  const promptStages = useMemo(() => activeFile === "Prompts.md" ? (dossier?.promptFiles || []).map((file) => ({ ...file, prompts: parsePromptCards(file.content) })) : [], [activeFile, dossier?.promptFiles]);
  const sceneStages = promptStages.filter((stage) => stage.kind === "scene");
  const imagePromptCount = sceneStages.reduce((total, stage) => total + stage.prompts.filter((prompt) => prompt.title.startsWith("FRAME-")).length, 0);
  const videoPromptCount = sceneStages.reduce((total, stage) => total + stage.prompts.filter((prompt) => prompt.title.startsWith("CLIP-")).length, 0);
  const completePromptPack = [content, ...promptStages.map((stage) => stage.content)].filter(Boolean).join("\n\n---\n\n");
  const steps = useMemo(() => activeFile === "plan.md" ? parsePlanSteps(content) : [], [activeFile, content]);
  const projectGroups = useMemo(() => groupBy === "type" ? groupByType(projects) : [{ label: "", projects }], [groupBy, projects]);
  const completedSteps = steps.filter((step) => /terminée|terminé|validée|publiée/i.test(step.status)).length;
  const hasUnsavedNotes = usersDraft !== savedUsersContent;

  async function saveUserNotes() {
    if (!selectedId || saving || !hasUnsavedNotes || conflict) return;
    setSaving(true);
    setError("");
    setNotice("");
    try {
      const response = await fetch(`${PROJECT_DOSSIER_API}/${encodeURIComponent(selectedId)}/users`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ content: usersDraft, expectedSha256: usersSha256 }),
      });
      const body = await response.json() as { saved?: boolean; sha256?: string; current?: { content: string; sha256: string }; error?: string };
      if (response.status === 409 && body.current) {
        setConflict(body.current);
        setError(body.error || "Le fichier a changé ailleurs; compare les deux versions avant de continuer.");
        return;
      }
      if (!response.ok || !body.sha256) throw new Error(body.error || "Enregistrement des remarques impossible.");
      setUsersSha256(body.sha256);
      setSavedUsersContent(usersDraft);
      writeStoredUserDraft(selectedId, null);
      setDossier((current) => current ? { ...current, files: { ...current.files, "users.md": usersDraft }, usersSha256: body.sha256! } : current);
      setNotice("Tes remarques sont enregistrées dans users.md sans reformulation.");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Enregistrement des remarques impossible.");
    } finally {
      setSaving(false);
    }
  }

  async function copy(value: string, label: string) {
    try {
      await copyText(value);
      setNotice(`${label} copié.`);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Copie impossible.");
    }
  }

  function selectProject(folderId: string) {
    if (hasUnsavedNotes && !window.confirm("Tu as des remarques non enregistrées. Changer de dossier et les abandonner ?")) return;
    if (hasUnsavedNotes) writeStoredUserDraft(selectedId, null);
    setSelectedId(folderId);
  }

  function updateUsersDraft(content: string) {
    setUsersDraft(content);
    setNotice("");
    if (!selectedId || !dossier) return;
    writeStoredUserDraft(selectedId, content === savedUsersContent
      ? null
      : { content, baseSha256: usersSha256 });
  }

  function loadRemoteNotes() {
    if (!conflict) return;
    if (usersDraft !== savedUsersContent && !window.confirm("Cela remplace la saisie locale de users.md par la version enregistrée. Copie ta saisie avant de continuer si tu veux la garder.")) return;
    setUsersDraft(conflict.content);
    setSavedUsersContent(conflict.content);
    setUsersSha256(conflict.sha256);
    writeStoredUserDraft(selectedId, null);
    setDossier((current) => current ? { ...current, files: { ...current.files, "users.md": conflict.content }, usersSha256: conflict.sha256 } : current);
    setConflict(null);
    setError("");
    setNotice("Version actuelle chargée; tu peux maintenant fusionner tes remarques puis enregistrer.");
  }

  const renderPromptFile = (stage: PromptStage) => {
    const frameCount = stage.prompts.filter((prompt) => prompt.title.startsWith("FRAME-")).length;
    const clipCount = stage.prompts.filter((prompt) => prompt.title.startsWith("CLIP-")).length;
    const stageLabel = stage.kind !== "scene"
      ? (stage.prompts.length ? `${stage.prompts.length} prompts` : "Guide d’étape")
      : (frameCount + clipCount ? `${frameCount} images de repère + ${clipCount} vidéo` : "Scène sans carte de prompt");
    return <details className={styles.promptStage} key={stage.fileName}>
      <summary><span>{stage.title}</span><small>{stageLabel}</small></summary>
      <div className={styles.fileActions}>
        <button type="button" onClick={() => void copy(stage.content, stage.title)}>Copier ce document</button>
        <button type="button" onClick={() => downloadText(`${dossier?.folderId}-${stage.fileName.split("/").join("-")}`, stage.content)}>Télécharger ce document</button>
      </div>
      {stage.prompts.map((prompt) => <article className={styles.promptCard} key={`${stage.fileName}-${prompt.title}`}>
        <div className={styles.promptHeading}><div><small>{prompt.title.startsWith("FRAME-") ? "IMAGE DE REPÈRE" : prompt.title.startsWith("CLIP-") ? "IMAGE-VERSUS-VIDÉO" : "PROMPT"}</small><h3>{prompt.title}</h3></div><button type="button" onClick={() => void copy(prompt.prompt, prompt.title)}>Copier ce prompt</button></div>
        {prompt.context ? <p className={styles.promptContext}>{prompt.context}</p> : null}
        <pre>{prompt.prompt}</pre>
      </article>)}
      {stage.prompts.length ? <details className={styles.sourceDetails}><summary>Lire le fichier complet</summary><pre>{stage.content}</pre></details> : <pre>{stage.content}</pre>}
    </details>;
  };

  return (
    <section className={styles.panel} aria-labelledby="project-dossier-title">
      <header className={styles.header}>
        <div>
          <span className={styles.eyebrow}>DOSSIERS LOCAUX · STUDIO ↔ CAPCUT</span>
          <h1 id="project-dossier-title">Projets et prompts</h1>
          <p>Consulte le plan et copie les prompts depuis cette interface. Tes remarques sont enregistrées dans le fichier users.md du dossier choisi.</p>
        </div>
        <div className={styles.headerActions}>
          <div className={styles.groupToggle} role="group" aria-label="Ordre de la liste des dossiers">
            <button type="button" className={groupBy === "none" ? styles.groupToggleSelected : ""} aria-pressed={groupBy === "none"} onClick={() => setGroupBy("none")}>Identifiant</button>
            <button type="button" className={groupBy === "type" ? styles.groupToggleSelected : ""} aria-pressed={groupBy === "type"} onClick={() => setGroupBy("type")}>Par type</button>
          </div>
          <button type="button" className={styles.secondaryButton} onClick={() => void loadList()} disabled={loading}>
            {loading ? "Lecture…" : "Actualiser"}
          </button>
        </div>
      </header>

      {error ? <p className={styles.error} role="alert">{error}</p> : null}
      {notice ? <p className={styles.notice} role="status">{notice}</p> : null}
      {loading && !projects.length ? <p className={styles.empty}>Chargement des dossiers locaux…</p> : null}
      {!loading && !projects.length && !error ? <p className={styles.empty}>Aucun dossier numérique n’est encore disponible.</p> : null}

      {projects.length ? <div className={styles.layout}>
        <nav className={styles.projectList} aria-label="Dossiers de projets">
          {projectGroups.map((group) => <div className={styles.projectGroup} key={group.label || "tous"}>
            {group.label ? <h3 className={styles.projectGroupTitle}>{group.label}<small>{group.projects.length}</small></h3> : null}
            {group.projects.map((project) => <button
              type="button"
              key={project.folderId}
              className={`${styles.projectButton} ${selectedId === project.folderId ? styles.projectSelected : ""}`}
              aria-current={selectedId === project.folderId ? "page" : undefined}
              onClick={() => selectProject(project.folderId)}
            ><span>{project.folderId}</span><strong>{project.title}</strong>{project.contentType ? <small>{project.contentType}</small> : null}</button>)}
          </div>)}
        </nav>

        <div className={styles.workspace}>
          {dossier ? <>
            <div className={styles.projectHeading}>
              <div><small>DOSSIER {dossier.folderId}{dossier.contentType ? ` · ${dossier.contentType}` : " · type à confirmer"}</small><h2>{dossier.title}</h2></div>
              <button type="button" className={styles.secondaryButton} onClick={() => downloadText(`${dossier.folderId}-${activeFile}`, activeFile === "users.md" ? usersDraft : content)} disabled={activeFile === "users.md" && hasUnsavedNotes}>
                Télécharger {activeFile}
              </button>
            </div>

            <div className={styles.tabs} role="tablist" aria-label="Fichiers du projet">
              {FILES.map((file) => <button type="button" role="tab" aria-selected={activeFile === file.id} key={file.id} className={activeFile === file.id ? styles.tabSelected : ""} onClick={() => setActiveFile(file.id)}>{file.label}</button>)}
            </div>

            {activeFile === "plan.md" ? <div className={styles.planPanel}>
              <div className={styles.progressHeading}><strong>Progression vérifiée</strong><span>{completedSteps} / {steps.length} étapes terminées</span></div>
              <div className={styles.progressTrack} aria-label={`${completedSteps} étapes sur ${steps.length} terminées`}><span style={{ width: `${steps.length ? Math.round(completedSteps / steps.length * 100) : 0}%` }} /></div>
              <ol className={styles.steps}>{steps.map((step) => {
                const done = /terminée|terminé|validée|publiée/i.test(step.status);
                return <li key={step.number} className={done ? styles.stepDone : ""}>
                  <span className={styles.stepMark} aria-label={done ? "Terminée" : "À faire"}>{done ? "✓" : step.number}</span>
                  <div><strong>{step.title}</strong><p>{step.criterion}</p><small>{step.status}</small></div>
                </li>;
              })}</ol>
              <details className={styles.sourceDetails}><summary>Lire le plan Markdown complet</summary><pre>{content}</pre></details>
              <div className={styles.fileActions}><button type="button" onClick={() => void copy(content, "Plan.md")}>Copier le plan</button></div>
            </div> : null}

            {activeFile === "Prompts.md" ? <div className={styles.promptPanel}>
              <div className={styles.fileActions}><button type="button" onClick={() => void copy(completePromptPack, "Pack complet Prompts")}>Copier tout le pack</button><span>{sceneStages.length} scènes · {imagePromptCount} prompts image + {videoPromptCount} prompts vidéo</span></div>
              <details className={styles.sourceDetails}><summary>Guide de départ — Prompts.md</summary><pre>{content}</pre></details>
              <div className={styles.promptStageGroups}>
                <section className={styles.promptStageGroup}>
                  <h3>Guides et règles communes</h3>
                  {promptStages.filter((stage) => stage.kind === "guide").map(renderPromptFile)}
                </section>
                <section className={styles.promptStageGroup}>
                  <h3>Clips — images de repère et prompt vidéo par scène</h3>
                  {sceneStages.map(renderPromptFile)}
                </section>
              </div>
            </div> : null}

            {activeFile === "Info.md" ? <div className={styles.documentPanel}>
              <div className={styles.fileActions}><button type="button" onClick={() => void copy(content, "Info.md")}>Copier les informations</button></div>
              <pre>{content}</pre>
            </div> : null}

            {activeFile === "users.md" ? <div className={styles.userPanel}>
              <p>Écris tes remarques avec tes mots. L’agent lit ce texte avant de retravailler; il ne le reformule pas. Enregistre pour écrire dans le vrai fichier users.md.</p>
              <textarea aria-label="Tes remarques pour l’agent" value={usersDraft} onChange={(event) => updateUsersDraft(event.target.value)} placeholder="Note ici un retour, une correction ou une décision…" />
              <div className={styles.userActions}>
                <span>{hasUnsavedNotes ? "Modifications non enregistrées" : "Fichier synchronisé"}</span>
                <div>
                  <button type="button" className={styles.secondaryButton} onClick={() => downloadText(`${dossier.folderId}-users.md`, usersDraft)}>Télécharger ma saisie</button>
                  <button type="button" className={styles.primaryButton} onClick={() => void saveUserNotes()} disabled={!hasUnsavedNotes || saving || Boolean(conflict)}>{saving ? "Enregistrement…" : "Enregistrer mes remarques"}</button>
                </div>
              </div>
              {conflict ? <div className={styles.conflict}>
                <strong>Une autre version a été enregistrée depuis l’ouverture.</strong>
                <p>Ta saisie reste dans l’éditeur. Compare les deux versions, copie-les si besoin, puis charge la version enregistrée pour pouvoir fusionner sans écraser le texte récent.</p>
                <div className={styles.fileActions}>
                  <button type="button" onClick={() => void copy(usersDraft, "Ta saisie locale")}>Copier ma saisie</button>
                  <button type="button" onClick={() => void copy(conflict.content, "Version enregistrée")}>Copier la version enregistrée</button>
                  <button type="button" onClick={loadRemoteNotes}>Charger la version enregistrée</button>
                </div>
                <details><summary>Afficher la version enregistrée</summary><pre>{conflict.content || "(fichier vide)"}</pre></details>
              </div> : null}
            </div> : null}
          </> : <p className={styles.empty}>{loading ? "Lecture du dossier…" : "Sélectionne un projet."}</p>}
        </div>
      </div> : null}
    </section>
  );
}
